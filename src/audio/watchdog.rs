//! Reopens output.audio when its callback stops being called without an
//! error, which a driver stuck in an xrun loop can do.

use std::sync::atomic::Ordering;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use tracing::{debug, error, info};

use super::{Error, Stats};
use crate::spec::WatchdogConfig;

/// A stream the watchdog can restart.
pub trait Reopen {
    type Stream: Send + 'static;
    /// Take the stream out, for the watchdog to drop elsewhere.
    fn take(&mut self) -> Option<Self::Stream>;
    /// Open the stream again with the same settings and player.
    /// `Error::Held` means the player could not be taken yet.
    fn open(&mut self) -> Result<(), Error>;
    /// The device, as the log names it.
    fn device(&self) -> &str;
}

/// Watches `Stats::frames` from the thread that owns the stream.
pub struct Watchdog<R: Reopen> {
    stream: R,
    dropper: Dropper<R::Stream>,
    stats: Arc<Stats>,
    config: WatchdogConfig,
    sample_rate: u32,
    frames: u64,
    /// when `frames` last moved or the stream last opened
    moved: Instant,
    retry: Option<Retry>,
}

/// A stall not yet reopened.
#[derive(Clone, Copy)]
struct Retry {
    at: Instant,
    /// the wait after a failed attempt, doubling up to `retry_max`
    wait: Duration,
    failures: u64,
}

impl<R: Reopen> Watchdog<R> {
    pub fn new(
        stream: R,
        stats: Arc<Stats>,
        config: WatchdogConfig,
        sample_rate: u32,
        now: Instant,
    ) -> Self {
        Self {
            frames: stats.frames.load(Ordering::Relaxed),
            stream,
            dropper: Dropper(None),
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
        if let Some(retry) = self.retry {
            return match now < retry.at {
                true => retry.at,
                false => self.attempt(now, retry),
            };
        }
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
        if let Some(stalled) = self.stream.take() {
            self.dropper.hand(stalled);
        }
        let retry = Retry {
            at: now,
            wait: self.config.retry_min,
            failures: 0,
        };
        self.attempt(now, retry)
    }

    // logged every time, unthrottled: output is dead until a reopen holds,
    // and the buffer size that stresses it is the user's to change
    fn attempt(&mut self, now: Instant, mut retry: Retry) -> Instant {
        debug!(
            device = self.stream.device(),
            failures = retry.failures,
            "reopening output.audio"
        );
        match self.stream.open() {
            Ok(()) => {
                info!(
                    device = self.stream.device(),
                    silent_ms = now.saturating_duration_since(self.moved).as_millis() as u64,
                    "output.audio reopened",
                );
                self.retry = None;
                self.moved = now;
                return now + self.after();
            }
            // a callback has the player for a moment: not a failure
            Err(Error::Held) => {
                let buffer = self.buffer();
                retry.at = now + if buffer.is_zero() { retry.wait } else { buffer };
            }
            Err(e) => {
                retry.failures += 1;
                error!(
                    error = format!("{:#}", anyhow::Error::new(e)),
                    failures = retry.failures,
                    retry_ms = retry.wait.as_millis() as u64,
                    "reopening output.audio failed",
                );
                retry.at = now + retry.wait;
                retry.wait = (retry.wait * 2).min(self.config.retry_max);
            }
        }
        self.retry = Some(retry);
        retry.at
    }

    /// One callback's worth of time, at the last callback's size.
    fn buffer(&self) -> Duration {
        let frames = self.stats.buffer_frames.load(Ordering::Relaxed);
        Duration::from_secs_f64(f64::from(frames) / f64::from(self.sample_rate.max(1)))
    }

    /// How long the callback may go uncalled: the lesser of the two
    /// thresholds when strict, else the greater. Before any callback the
    /// buffer is unknown, and `threshold` stands alone.
    fn after(&self) -> Duration {
        let buffers = self.buffer() * self.config.threshold_buffers;
        match (buffers.is_zero(), self.config.strict) {
            (true, _) => self.config.threshold,
            (false, true) => buffers.min(self.config.threshold),
            (false, false) => buffers.max(self.config.threshold),
        }
    }
}

/// Drops streams off the thread that owns them: a stalled stream's drop
/// can block inside the driver for good, and then only this thread is lost.
struct Dropper<S>(Option<mpsc::Sender<S>>);

impl<S: Send + 'static> Dropper<S> {
    fn hand(&mut self, stream: S) {
        let tx = self.0.get_or_insert_with(|| {
            let (tx, rx) = mpsc::channel::<S>();
            // a failed spawn drops `rx`, so the send below fails
            let _ = std::thread::Builder::new()
                .name("stream drop".into())
                .spawn(move || rx.into_iter().for_each(drop));
            tx
        });
        // cpal 0.18's streams are Send on every host, so this leaks only
        // when no thread could be spawned: a leak beats a hung session
        if let Err(mpsc::SendError(stream)) = tx.send(stream) {
            std::mem::forget(stream);
        }
    }
}

#[cfg(test)]
mod tests;
