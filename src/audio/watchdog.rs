//! Reopens output.audio when its callback stops being called without an
//! error, which a driver stuck in an xrun loop can do.
//!
//! The watchdog runs on its own thread, which owns the stream from its
//! first open, so a slow open or drop never holds up the session or view.

use std::sync::atomic::{AtomicBool, Ordering};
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
    /// The frames per callback the next open asks for; `None` leaves it to
    /// the platform.
    fn buffer(&self) -> Option<u32>;
    /// Ask for `frames` from the next open on, as far as the device allows;
    /// returns what will be asked.
    fn resize(&mut self, frames: u32) -> u32;
}

/// The output thread, which stops once this drops. It is not joined: a
/// driver that blocks the final drop must not hold up the session.
pub struct Running {
    stop: Arc<AtomicBool>,
    thread: std::thread::Thread,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.thread.unpark();
    }
}

/// Open a stream with `open` on a new thread, then watch it there until
/// the returned [`Running`] drops. Returns once the first open has.
pub(crate) fn spawn<R, F>(
    open: F,
    stats: Arc<Stats>,
    config: WatchdogConfig,
    sample_rate: u32,
) -> Result<Running, Error>
where
    R: Reopen,
    F: FnOnce() -> Result<R, Error> + Send + 'static,
{
    let (tx, rx) = mpsc::sync_channel(1);
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = Arc::clone(&stop);
    let handle = std::thread::Builder::new()
        .name("output.audio".into())
        .spawn(move || {
            let stream = match open() {
                Ok(stream) => stream,
                Err(e) => {
                    let _ = tx.send(Err(e));
                    return;
                }
            };
            let _ = tx.send(Ok(()));
            let mut dog = Watchdog::new(stream, stats, config, sample_rate, Box::new(Instant::now));
            while !stopped.load(Ordering::Relaxed) {
                let next = dog.check();
                std::thread::park_timeout(next.saturating_duration_since(Instant::now()));
            }
        })
        .map_err(|e| Error::Thread {
            source: Arc::new(e),
        })?;
    match rx.recv() {
        Ok(opened) => opened.map(|()| Running {
            stop,
            thread: handle.thread().clone(),
        }),
        Err(_) => Err(Error::Thread {
            source: Arc::new(std::io::Error::other("ended before the stream opened")),
        }),
    }
}

/// Watches `Stats::frames` from the thread that owns the stream.
pub(crate) struct Watchdog<R: Reopen> {
    stream: R,
    dropper: Dropper<R::Stream>,
    stats: Arc<Stats>,
    config: WatchdogConfig,
    sample_rate: u32,
    clock: Box<dyn Fn() -> Instant + Send>,
    frames: u64,
    /// when `frames` last moved or the stream last opened
    moved: Instant,
    /// the last frame before output went silent, while it is
    silent_since: Option<Instant>,
    state: State,
    /// when the last reopen was tried
    tried: Option<Instant>,
    /// stalls and refused opens at the current buffer size, all session
    failures: u32,
    /// whether a reopened stream's first callback size is yet to be logged
    unheard: bool,
    /// whether the device would take no more frames
    topped: bool,
}

#[derive(Clone, Copy)]
enum State {
    Playing,
    /// down, reopening at `at`
    Down {
        at: Instant,
    },
}

impl<R: Reopen> Watchdog<R> {
    pub(crate) fn new(
        stream: R,
        stats: Arc<Stats>,
        config: WatchdogConfig,
        sample_rate: u32,
        clock: Box<dyn Fn() -> Instant + Send>,
    ) -> Self {
        let now = clock();
        Self {
            frames: stats.frames.load(Ordering::Relaxed),
            moved: now,
            silent_since: None,
            stream,
            dropper: Dropper(None),
            stats,
            config,
            sample_rate,
            clock,
            state: State::Playing,
            tried: None,
            failures: 0,
            unheard: false,
            topped: false,
        }
    }

    /// Reopen the stream if it has stalled, or retry a reopen that failed.
    /// Returns when it next needs a look.
    pub(crate) fn check(&mut self) -> Instant {
        let now = (self.clock)();
        let frames = self.stats.frames.load(Ordering::Relaxed);
        if frames != self.frames {
            self.frames = frames;
            self.moved = now;
            self.silent_since = None;
        }
        let actual = self.stats.buffer_frames.load(Ordering::Relaxed);
        if self.unheard && actual != 0 {
            self.unheard = false;
            info!(
                asked = self.stats.asked_frames.load(Ordering::Relaxed),
                actual, "output.audio buffer",
            );
        }
        match self.state {
            State::Playing => self.watch(now),
            State::Down { at } if now < at => at,
            State::Down { .. } => self.attempt(),
        }
    }

    fn watch(&mut self, now: Instant) -> Instant {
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
        self.silent_since.get_or_insert(self.moved);
        if let Some(stalled) = self.stream.take() {
            self.dropper.hand(stalled);
        }
        self.failed();
        // attempts are `retry` apart, however soon the stream died
        let at = self
            .tried
            .map_or(now, |tried| (tried + self.config.retry).max(now));
        self.state = State::Down { at };
        match at <= now {
            true => self.attempt(),
            false => at,
        }
    }

    /// Count a failure at the current size, and double the size after two,
    /// up to `buffer_max`; never down, and never when `buffer_strict`.
    fn failed(&mut self) {
        self.failures += 1;
        if self.config.buffer_strict || self.topped || self.failures < 2 {
            return;
        }
        let now = match self.stream.buffer() {
            Some(frames) => frames,
            None => self.stats.buffer_frames.load(Ordering::Relaxed),
        };
        let next = now.saturating_mul(2).min(self.config.buffer_max);
        if now == 0 || next <= now {
            return;
        }
        let next = self.stream.resize(next);
        if next <= now {
            self.topped = true;
            return;
        }
        self.failures = 0;
        error!(
            device = self.stream.device(),
            buffer = now,
            next,
            "buffer {now} failed twice; reopening at {next}",
        );
    }

    // logged every time, unthrottled: output is dead until a reopen holds,
    // and the buffer size that stresses it is the user's to change
    fn attempt(&mut self) -> Instant {
        debug!(device = self.stream.device(), "reopening output.audio");
        // the size the new stream's first callback reports, not the old one's
        self.stats.buffer_frames.store(0, Ordering::Relaxed);
        let opened = self.stream.open();
        // an open can be slow, and the new stream's time starts after it
        let now = (self.clock)();
        match opened {
            Ok(()) => {
                let since = self.silent_since.unwrap_or(self.moved);
                info!(
                    device = self.stream.device(),
                    asked = self.stats.asked_frames.load(Ordering::Relaxed),
                    silent_ms = now.saturating_duration_since(since).as_millis() as u64,
                    "output.audio reopened",
                );
                self.tried = Some(now);
                self.frames = self.stats.frames.load(Ordering::Relaxed);
                self.moved = now;
                self.unheard = true;
                self.state = State::Playing;
                now + self.after()
            }
            // a callback has the player for a moment: not an attempt
            Err(Error::Held) => {
                let at = self.poll(now);
                self.state = State::Down { at };
                at
            }
            Err(e) => {
                self.tried = Some(now);
                error!(
                    device = self.stream.device(),
                    error = format!("{:#}", anyhow::Error::new(e)),
                    retry_ms = self.config.retry.as_millis() as u64,
                    "reopening output.audio failed",
                );
                self.failed();
                let at = now + self.config.retry;
                self.state = State::Down { at };
                at
            }
        }
    }

    /// The next look while waiting on a callback: a buffer from `now`, at
    /// the size asked for, as none has run yet.
    fn poll(&self, now: Instant) -> Instant {
        let frames = self.stream.buffer().unwrap_or(0);
        let buffer =
            Duration::from_secs_f64(f64::from(frames) / f64::from(self.sample_rate.max(1)));
        now + if buffer.is_zero() {
            self.after()
        } else {
            buffer
        }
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
