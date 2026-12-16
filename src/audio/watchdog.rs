//! Reopens output.audio when its callback stops being called without an
//! error, which a driver stuck in an xrun loop can do.

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tracing::{error, info};

use super::{Error, Stats};
use crate::spec::OutputAudioConfig;

/// A stream the watchdog can restart.
pub trait Reopen {
    /// Drop the stream and open it again with the same settings.
    fn reopen(&mut self) -> Result<(), Error>;
    /// The device, as the log names it.
    fn device(&self) -> &str;
}

/// Watches `Stats::frames` from the thread that owns the stream, since a
/// stream need not be `Send`.
pub struct Watchdog<R> {
    stream: R,
    stats: Arc<Stats>,
    config: OutputAudioConfig,
    sample_rate: u32,
    frames: u64,
    /// when `frames` last moved or the stream last opened
    moved: Instant,
    /// after a failed reopen: when to try again, and the wait after that
    retry: Option<(Instant, Duration)>,
}

impl<R: Reopen> Watchdog<R> {
    pub fn new(
        stream: R,
        stats: Arc<Stats>,
        config: OutputAudioConfig,
        sample_rate: u32,
        now: Instant,
    ) -> Self {
        Self {
            frames: stats.frames.load(Ordering::Relaxed),
            stream,
            stats,
            config,
            sample_rate,
            moved: now,
            retry: None,
        }
    }

    /// Reopen the stream if it has stalled, or retry a reopen that failed.
    /// Returns when it next needs a look.
    pub fn check(&mut self, now: Instant) -> Instant {
        let frames = self.stats.frames.load(Ordering::Relaxed);
        if frames != self.frames {
            self.frames = frames;
            self.moved = now;
            self.retry = None;
        }
        match self.retry {
            Some((at, _)) if now < at => at,
            Some((_, wait)) => self.attempt(now, wait),
            None => {
                let after = self.after();
                let silent = now.saturating_duration_since(self.moved);
                if silent < after {
                    return self.moved + after;
                }
                self.stats.stalls.fetch_add(1, Ordering::Relaxed);
                error!(
                    device = self.stream.device(),
                    buffer_frames = self.stats.buffer_frames.load(Ordering::Relaxed),
                    silent_ms = silent.as_millis() as u64,
                    "output.audio stalled; reopening",
                );
                self.attempt(now, after.min(self.config.retry))
            }
        }
    }

    fn attempt(&mut self, now: Instant, wait: Duration) -> Instant {
        match self.stream.reopen() {
            Ok(()) => {
                info!(device = self.stream.device(), "output.audio reopened");
                self.retry = None;
                self.moved = now;
                now + self.after()
            }
            Err(e) => {
                let e = anyhow::Error::new(e);
                error!(
                    error = format!("{e:#}"),
                    retry_ms = wait.as_millis() as u64,
                    "reopening output.audio",
                );
                let at = now + wait;
                self.retry = Some((at, (wait * 2).min(self.config.retry)));
                at
            }
        }
    }

    /// How long the callback may go uncalled: `stall`, or `stall_buffers`
    /// of the last callback's size if that is longer.
    fn after(&self) -> Duration {
        let frames = self.stats.buffer_frames.load(Ordering::Relaxed);
        let buffers = f64::from(frames) * f64::from(self.config.stall_buffers);
        let buffers = Duration::from_secs_f64(buffers / f64::from(self.sample_rate.max(1)));
        buffers.max(self.config.stall)
    }
}

#[cfg(test)]
mod tests;
