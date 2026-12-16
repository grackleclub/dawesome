//! Reopens output.audio or input.audio when its callback stops being
//! called without an error, which a driver stuck in an xrun loop can do.
//!
//! The watchdog runs on its own thread, which owns the streams from their
//! first open, so a slow open or drop never holds up the session or view.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use super::fault::ms;
use super::{Error, Stats};
use crate::log::Log;
use crate::spec::{BufferConfig, StreamName, WatchdogConfig};

/// What the watchdog saw and did, each on the device it names.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Event {
    /// the output's first callback since it opened, and its size
    Measured {
        device: String,
        wanted: u32,
        got: u32,
    },
    /// `stream`'s frames stopped for `silent`; `buffer` is its last
    /// callback's size, or the size it opened at when none has run since
    Stalled {
        stream: StreamName,
        device: String,
        buffer: u32,
        silent: Duration,
    },
    /// the device kept its own size, so a larger ask would change nothing
    Ignored {
        device: String,
        wanted: u32,
        got: u32,
    },
    /// two failures at `current`; every stream reopens at `next`
    SteppedUp {
        device: String,
        attempt: u32,
        current: u32,
        next: u32,
    },
    Reopening {
        stream: StreamName,
        device: String,
    },
    Reopened {
        stream: StreamName,
        device: String,
        buffer: u32,
        silent: Duration,
    },
    ReopenFailed {
        stream: StreamName,
        device: String,
        error: String,
        retry: Duration,
    },
}

impl Log for Event {
    fn level(&self) -> tracing::Level {
        match self {
            Self::Stalled { .. } | Self::SteppedUp { .. } | Self::ReopenFailed { .. } => {
                tracing::Level::ERROR
            }
            Self::Ignored { .. } => tracing::Level::WARN,
            Self::Measured { .. } | Self::Reopened { .. } => tracing::Level::INFO,
            Self::Reopening { .. } => tracing::Level::DEBUG,
        }
    }

    fn emit(&self) {
        let level = self.level();
        match self {
            Self::Measured {
                device,
                wanted,
                got,
            } => crate::log::at!(
                level,
                target: "output.audio",
                device,
                wanted,
                got,
                "buffer measured"
            ),
            Self::Stalled {
                stream,
                device,
                buffer,
                silent,
            } => super::stream_event!(
                level,
                *stream,
                device,
                buffer,
                silent_ms = ms(*silent),
                "stalled"
            ),
            Self::Ignored {
                device,
                wanted,
                got,
            } => crate::log::at!(
                level,
                target: "output.audio",
                device,
                wanted,
                got,
                "buffer size ignored by the device; not stepping"
            ),
            Self::SteppedUp {
                device,
                attempt,
                current,
                next,
            } => crate::log::at!(
                level,
                target: "output.audio",
                device,
                attempt,
                buffer_current = current,
                buffer_next = next,
                "buffer failed, falling back to larger"
            ),
            Self::Reopening { stream, device } => {
                super::stream_event!(level, *stream, device, "reopening")
            }
            Self::Reopened {
                stream,
                device,
                buffer,
                silent,
            } => super::stream_event!(
                level,
                *stream,
                device,
                buffer,
                silent_ms = ms(*silent),
                "reopened"
            ),
            Self::ReopenFailed {
                stream,
                device,
                error,
                retry,
            } => super::stream_event!(
                level,
                *stream,
                device,
                error,
                retry_ms = ms(*retry),
                "reopen failed"
            ),
        }
    }
}

/// The streams the watchdog can restart: output.audio, and input.audio
/// when there is one.
pub trait Reopen {
    type Stream: Send + 'static;
    /// Whether there is an input.audio stream.
    fn input(&self) -> bool;
    /// Take `stream` out, for the watchdog to drop elsewhere.
    fn take(&mut self, stream: StreamName) -> Option<Self::Stream>;
    /// Open `stream` again with the same settings and parts.
    /// `Error::Held` means a callback has its parts for a moment.
    fn open(&mut self, stream: StreamName) -> Result<(), Error>;
    /// The device, as the log names it.
    fn device(&self) -> &str;
    /// The frames per callback the next open asks for; `None` leaves it to
    /// the platform.
    fn buffer(&self) -> Option<u32>;
    /// The frames `stream` asks for when it next opens, or asked when it
    /// last did; `None` for the platform's.
    fn asked(&self, stream: StreamName) -> Option<u32>;
    /// Ask for `frames` from each stream's next open on, as far as the
    /// device allows; returns what the output will ask.
    fn resize(&mut self, frames: u32) -> u32;
}

/// The output thread, which stops once this drops. It is not joined: a
/// driver that blocks the final drop must not hold up the session.
pub struct Running {
    stop: Arc<AtomicBool>,
    thread: std::thread::Thread,
    /// whether input.audio opened
    pub(crate) input: bool,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.thread.unpark();
    }
}

/// Open the streams with `open` on a new thread, then watch them there
/// until the returned [`Running`] drops. Returns once the first open has.
pub(crate) fn spawn<R, F>(
    open: F,
    stats: Arc<Stats>,
    config: WatchdogConfig,
    buffer: BufferConfig,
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
            let streams = match open() {
                Ok(streams) => streams,
                Err(e) => {
                    let _ = tx.send(Err(e));
                    return;
                }
            };
            let _ = tx.send(Ok(streams.input()));
            let clock = Box::new(Instant::now);
            let log = Box::new(crate::log::emit::<Event>);
            let mut dog = Watchdog::new(streams, stats, config, buffer, sample_rate, clock, log);
            while !stopped.load(Ordering::Relaxed) {
                let next = dog.check();
                std::thread::park_timeout(next.saturating_duration_since(Instant::now()));
            }
        })
        .map_err(|e| Error::Thread {
            source: Arc::new(e),
        })?;
    match rx.recv() {
        Ok(opened) => opened.map(|input| Running {
            stop,
            thread: handle.thread().clone(),
            input,
        }),
        Err(_) => Err(Error::Thread {
            source: Arc::new(std::io::Error::other("ended before the stream opened")),
        }),
    }
}

/// Watches each stream's frame counter from the thread that owns them.
pub(crate) struct Watchdog<R: Reopen> {
    streams: R,
    dropper: Dropper<R::Stream>,
    stats: Arc<Stats>,
    config: WatchdogConfig,
    /// never fall back to a larger size
    fixed: bool,
    /// where to step from each size
    buffer: BufferConfig,
    sample_rate: u32,
    clock: Box<dyn Fn() -> Instant + Send>,
    /// called as each event happens, so a reopen logs before the open's own
    sink: Box<dyn FnMut(Event) + Send>,
    /// output.audio, then input.audio when there is one
    watches: Vec<Watch>,
    /// stalls and refused opens at the current size, of either stream,
    /// all session
    failures: u32,
    /// whether an opened output's first callback size is yet to be logged
    unheard: bool,
    /// the output's last first-callback size, which a platform size steps
    /// from
    got: Option<u32>,
    /// whether the device would take no more frames
    topped: bool,
    /// the size the output last asked for and the one its first callback
    /// had, when they differ: a device that ignores the size cannot be
    /// helped by a larger one
    ignored: Option<(u32, u32)>,
    /// whether `ignored` has been logged this session
    told: bool,
}

/// One stream's watch.
struct Watch {
    stream: StreamName,
    frames: u64,
    /// when `frames` last moved or the stream last opened
    moved: Instant,
    /// the last frame before it went silent, while it is
    silent_since: Option<Instant>,
    state: State,
    /// when its last reopen was tried
    tried: Option<Instant>,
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
        streams: R,
        stats: Arc<Stats>,
        config: WatchdogConfig,
        buffer: BufferConfig,
        sample_rate: u32,
        clock: Box<dyn Fn() -> Instant + Send>,
        sink: Box<dyn FnMut(Event) + Send>,
    ) -> Self {
        let now = clock();
        let mut names = vec![StreamName::OutputAudio];
        if streams.input() {
            names.push(StreamName::InputAudio);
        }
        let watches = names
            .into_iter()
            .map(|stream| Watch {
                stream,
                frames: counter(&stats, stream).load(Ordering::Relaxed),
                moved: now,
                silent_since: None,
                state: State::Playing,
                tried: None,
            })
            .collect();
        Self {
            streams,
            dropper: Dropper(None),
            stats,
            config,
            fixed: buffer.fixed,
            buffer,
            sample_rate,
            clock,
            sink,
            watches,
            failures: 0,
            unheard: true,
            got: None,
            topped: false,
            ignored: None,
            told: false,
        }
    }

    fn log(&mut self, event: Event) {
        (self.sink)(event);
    }

    /// Reopen each stream that has stalled, or retry a reopen that failed.
    /// Returns when it next needs a look.
    pub(crate) fn check(&mut self) -> Instant {
        let now = (self.clock)();
        for watch in &mut self.watches {
            let frames = counter(&self.stats, watch.stream).load(Ordering::Relaxed);
            if frames != watch.frames {
                watch.frames = frames;
                watch.moved = now;
                watch.silent_since = None;
            }
        }
        let actual = self.stats.buffer_frames.load(Ordering::Relaxed);
        if self.unheard && actual != 0 {
            self.unheard = false;
            let asked = self.streams.asked(StreamName::OutputAudio);
            self.log(Event::Measured {
                device: self.streams.device().to_string(),
                wanted: asked.unwrap_or(0),
                got: actual,
            });
            self.got = Some(actual);
            // the platform's size has nothing to honour
            self.ignored = asked
                .filter(|&asked| asked != actual)
                .map(|asked| (asked, actual));
        }
        let mut next = now + self.after();
        for i in 0..self.watches.len() {
            let at = match self.watches[i].state {
                State::Playing => self.watch(i, now),
                State::Down { at } if now < at => at,
                State::Down { .. } => self.attempt(i),
            };
            next = next.min(at);
        }
        next
    }

    fn watch(&mut self, i: usize, now: Instant) -> Instant {
        let after = self.after();
        let watch = &self.watches[i];
        let silent = now.saturating_duration_since(watch.moved);
        if silent < after {
            return watch.moved + after;
        }
        let stream = watch.stream;
        self.stats.stalls.fetch_add(1, Ordering::Relaxed);
        self.log(Event::Stalled {
            stream,
            device: self.streams.device().to_string(),
            buffer: self.size(stream),
            silent,
        });
        let watch = &mut self.watches[i];
        watch.silent_since.get_or_insert(watch.moved);
        // a step takes every stream down; otherwise only this one
        if !self.failed() {
            self.down(i, now);
        }
        match self.watches[i].state {
            State::Down { at } if at <= now => self.attempt(i),
            State::Down { at } => at,
            State::Playing => now,
        }
    }

    /// Take stream `i` down, to reopen `retry` after its last attempt, or
    /// now if that has passed.
    fn down(&mut self, i: usize, now: Instant) {
        let watch = &mut self.watches[i];
        if let Some(stalled) = self.streams.take(watch.stream) {
            self.dropper.hand(stalled);
        }
        let at = watch
            .tried
            .map_or(now, |tried| (tried + self.config.retry).max(now));
        watch.state = State::Down { at };
    }

    /// Count a failure at the current size, and after two step every
    /// stream up to the size `fallback` gives, taking each down to reopen
    /// at it. Never down, and never when `fixed`. Whether it stepped.
    fn failed(&mut self) -> bool {
        self.failures += 1;
        if self.fixed || self.topped || self.failures < 2 {
            return false;
        }
        if let Some((asked, actual)) = self.ignored {
            if !self.told {
                self.told = true;
                self.log(Event::Ignored {
                    device: self.streams.device().to_string(),
                    wanted: asked,
                    got: actual,
                });
            }
            return false;
        }
        // a platform size steps from the size it turned out to be
        let Some(now) = self.streams.buffer().or(self.got) else {
            return false;
        };
        let Some(next) = self.buffer.next(now) else {
            return false;
        };
        let next = self.streams.resize(next);
        if next <= now {
            self.topped = true;
            return false;
        }
        self.log(Event::SteppedUp {
            device: self.streams.device().to_string(),
            attempt: self.failures,
            current: now,
            next,
        });
        self.failures = 0;
        let at = (self.clock)();
        for i in 0..self.watches.len() {
            self.down(i, at);
        }
        true
    }

    // logged every time, unthrottled: a stream is dead until a reopen
    // holds, and the buffer size that stresses it is the user's to change
    fn attempt(&mut self, i: usize) -> Instant {
        let stream = self.watches[i].stream;
        self.log(Event::Reopening {
            stream,
            device: self.streams.device().to_string(),
        });
        // the size the new stream's first callback reports, not the old one's
        match stream {
            StreamName::InputAudio => self.stats.input_buffer_frames.store(0, Ordering::Relaxed),
            _ => self.stats.buffer_frames.store(0, Ordering::Relaxed),
        }
        let opened = self.streams.open(stream);
        // an open can be slow, and the new stream's time starts after it
        let now = (self.clock)();
        match opened {
            Ok(()) => {
                let after = self.after();
                let watch = &self.watches[i];
                let since = watch.silent_since.unwrap_or(watch.moved);
                self.log(Event::Reopened {
                    stream,
                    device: self.streams.device().to_string(),
                    buffer: self.streams.asked(stream).unwrap_or(0),
                    silent: now.saturating_duration_since(since),
                });
                let watch = &mut self.watches[i];
                watch.tried = Some(now);
                watch.frames = counter(&self.stats, stream).load(Ordering::Relaxed);
                watch.moved = now;
                watch.state = State::Playing;
                if stream == StreamName::OutputAudio {
                    self.unheard = true;
                }
                now + after
            }
            // a callback has the parts for a moment: not an attempt
            Err(Error::Held) => {
                let at = self.poll(now);
                self.watches[i].state = State::Down { at };
                at
            }
            Err(e) => {
                self.watches[i].tried = Some(now);
                self.log(Event::ReopenFailed {
                    stream,
                    device: self.streams.device().to_string(),
                    error: format!("{:#}", anyhow::Error::new(e)),
                    retry: self.config.retry,
                });
                if !self.failed() {
                    self.watches[i].state = State::Down {
                        at: now + self.config.retry,
                    };
                }
                match self.watches[i].state {
                    State::Down { at } => at,
                    State::Playing => now,
                }
            }
        }
    }

    /// `stream`'s size: its last callback's, or the size it opened at
    /// when no callback has run since.
    fn size(&self, stream: StreamName) -> u32 {
        let actual = match stream {
            StreamName::InputAudio => &self.stats.input_buffer_frames,
            _ => &self.stats.buffer_frames,
        };
        match actual.load(Ordering::Relaxed) {
            0 => self.streams.asked(stream).unwrap_or(0),
            frames => frames,
        }
    }

    /// The next look while waiting on a callback: a buffer from `now`, at
    /// the size asked for, as none has run yet.
    fn poll(&self, now: Instant) -> Instant {
        let frames = self.streams.buffer().unwrap_or(0);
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

/// The frame counter the watchdog reads for `stream`.
fn counter(stats: &Stats, stream: StreamName) -> &AtomicU64 {
    match stream {
        StreamName::InputAudio => &stats.input_frames,
        _ => &stats.frames,
    }
}

#[cfg(test)]
mod tests;
