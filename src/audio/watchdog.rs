//! Reopens output.audio or input.audio when its callback stops being
//! called without an error, which a driver stuck in an xrun loop can do.
//!
//! The watchdog runs on its own thread, which owns the streams from their
//! first open, so a slow open or drop never holds up the session or view.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use super::{events, Error, Stats};
use crate::spec::{BufferConfig, StreamName, WatchdogConfig};

/// What the watchdog decided, for its caller to log and then do.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Action {
    /// the output's first callback since it opened, and its size
    Measured {
        wanted: u32,
        got: u32,
    },
    /// `stream`'s frames stopped for `silent`, so it goes down; `buffer`
    /// is its last callback's size, or the size it opened at when none
    /// has run since
    Stalled {
        stream: StreamName,
        buffer: u32,
        silent: Duration,
    },
    /// the device kept its own size, so a larger ask would change nothing
    Ignored {
        wanted: u32,
        got: u32,
    },
    /// `attempt` failures at `current`; every stream reopens at `next`
    FallBack {
        attempt: u32,
        current: u32,
        next: u32,
    },
    Reopen {
        stream: StreamName,
    },
}

/// How a reopen went.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Reopened {
    Opened {
        stream: StreamName,
        buffer: u32,
        silent: Duration,
    },
    Failed {
        stream: StreamName,
        error: String,
        retry: Duration,
    },
}

/// The watchdog's next step: an action, or when to look again.
#[derive(Debug, PartialEq)]
pub(crate) enum Step {
    Act(Action),
    Wait(Instant),
}

/// One decision: `action` hears it before it is done, so a reopen shows
/// during a slow open and ahead of the open's own line, then `reopened`
/// hears how a reopen went. Returns when to look again, once there is
/// nothing to do.
pub(crate) fn step<R: Reopen>(
    dog: &mut Watchdog<R>,
    mut action: impl FnMut(&Action),
    mut reopened: impl FnMut(&Reopened),
) -> Option<Instant> {
    match dog.decide() {
        Step::Act(next) => {
            action(&next);
            if let Some(result) = dog.act(next) {
                reopened(&result);
            }
            None
        }
        Step::Wait(at) => Some(at),
    }
}

fn report(action: &Action, device: &str) {
    match *action {
        Action::Measured { wanted, got } => events::measured(device, wanted, got),
        Action::Stalled {
            stream,
            buffer,
            silent,
        } => events::stalled(stream, device, buffer, silent),
        Action::Ignored { wanted, got } => events::ignored(device, wanted, got),
        Action::FallBack {
            attempt,
            current,
            next,
        } => events::fell_back(device, attempt, current, next),
        Action::Reopen { stream } => events::reopening(stream, device),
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
    /// `frames`, as far as the device allows.
    fn fit(&self, frames: u32) -> u32;
    /// Ask for `frames`, as [`Reopen::fit`] gave, from each stream's next
    /// open on.
    fn resize(&mut self, frames: u32);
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
    spawn_with(open, stats, config, buffer, sample_rate, Wall)
}

/// The time the watchdog reads and waits on.
pub(crate) trait Clock: Clone + Send + 'static {
    fn now(&self) -> Instant;
    /// Wait until `at`, or less when the thread is unparked to stop.
    fn wait_until(&self, at: Instant);
}

/// The wall clock.
#[derive(Clone, Copy)]
struct Wall;

impl Clock for Wall {
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn wait_until(&self, at: Instant) {
        std::thread::park_timeout(at.saturating_duration_since(Instant::now()));
    }
}

/// [`spawn`] on `clock`.
pub(crate) fn spawn_with<R, F, C>(
    open: F,
    stats: Arc<Stats>,
    config: WatchdogConfig,
    buffer: BufferConfig,
    sample_rate: u32,
    clock: C,
) -> Result<Running, Error>
where
    R: Reopen,
    F: FnOnce() -> Result<R, Error> + Send + 'static,
    C: Clock,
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
            let now = clock.clone();
            let device = streams.device().to_string();
            let mut dog = Watchdog::new(
                streams,
                stats,
                config,
                buffer,
                sample_rate,
                Box::new(move || now.now()),
            );
            while !stopped.load(Ordering::Relaxed) {
                let logged = step(
                    &mut dog,
                    |action| report(action, &device),
                    |reopened| match reopened {
                        Reopened::Opened {
                            stream,
                            buffer,
                            silent,
                        } => events::reopened(*stream, &device, *buffer, *silent),
                        Reopened::Failed {
                            stream,
                            error,
                            retry,
                        } => events::reopen_failed(*stream, &device, error, *retry),
                    },
                );
                if let Some(at) = logged {
                    clock.wait_until(at);
                }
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
    /// what an action decided next, done before anything new is looked at
    queued: std::collections::VecDeque<Action>,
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
            queued: std::collections::VecDeque::new(),
            watches,
            failures: 0,
            unheard: true,
            got: None,
            topped: false,
            ignored: None,
            told: false,
        }
    }

    /// What to do next: measure the output's first callback, take down a
    /// stream that has stalled, or reopen one that is due; else when to
    /// look again.
    pub(crate) fn decide(&mut self) -> Step {
        if let Some(action) = self.queued.pop_front() {
            return Step::Act(action);
        }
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
            self.got = Some(actual);
            // the platform's size has nothing to honour
            self.ignored = asked
                .filter(|&asked| asked != actual)
                .map(|asked| (asked, actual));
            return Step::Act(Action::Measured {
                wanted: asked.unwrap_or(0),
                got: actual,
            });
        }
        let after = self.after();
        let mut next = now + after;
        for watch in &self.watches {
            let at = match watch.state {
                State::Playing => watch.moved + after,
                State::Down { at } => at,
            };
            if at > now {
                next = next.min(at);
                continue;
            }
            let stream = watch.stream;
            return Step::Act(match watch.state {
                State::Playing => Action::Stalled {
                    stream,
                    buffer: self.size(stream),
                    silent: now.saturating_duration_since(watch.moved),
                },
                State::Down { .. } => Action::Reopen { stream },
            });
        }
        Step::Wait(next)
    }

    /// Do `action`; a reopen returns how it went.
    pub(crate) fn act(&mut self, action: Action) -> Option<Reopened> {
        match action {
            Action::Measured { .. } | Action::Ignored { .. } => None,
            Action::Stalled { stream, .. } => {
                self.stats.stalls.fetch_add(1, Ordering::Relaxed);
                let i = self.index(stream);
                let watch = &mut self.watches[i];
                watch.silent_since.get_or_insert(watch.moved);
                // a fall back takes every stream down; otherwise only this one
                if !self.failed() {
                    self.down(i, (self.clock)());
                }
                None
            }
            Action::FallBack { next, .. } => {
                self.streams.resize(next);
                self.failures = 0;
                let at = (self.clock)();
                for i in 0..self.watches.len() {
                    self.down(i, at);
                }
                None
            }
            Action::Reopen { stream } => self.attempt(self.index(stream)),
        }
    }

    fn index(&self, stream: StreamName) -> usize {
        self.watches
            .iter()
            .position(|watch| watch.stream == stream)
            .expect("an action names a stream the watchdog watches")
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

    /// Count a failure at the current size, and after two queue a fall
    /// back to the size `fallback` gives. Never down, and never when
    /// `fixed`. Whether it queued one.
    fn failed(&mut self) -> bool {
        self.failures += 1;
        if self.fixed || self.topped || self.failures < 2 {
            return false;
        }
        if let Some((wanted, got)) = self.ignored {
            if !self.told {
                self.told = true;
                self.queued.push_back(Action::Ignored { wanted, got });
            }
            return false;
        }
        // a platform size steps from the size it turned out to be
        let Some(current) = self.streams.buffer().or(self.got) else {
            return false;
        };
        let Some(next) = self.buffer.next(current) else {
            return false;
        };
        let next = self.streams.fit(next);
        if next <= current {
            self.topped = true;
            return false;
        }
        self.queued.push_back(Action::FallBack {
            attempt: self.failures,
            current,
            next,
        });
        true
    }

    // every attempt is returned, unthrottled: a stream is dead until a
    // reopen holds, and the buffer size that stresses it is the user's
    fn attempt(&mut self, i: usize) -> Option<Reopened> {
        let stream = self.watches[i].stream;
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
                let watch = &mut self.watches[i];
                let since = watch.silent_since.unwrap_or(watch.moved);
                watch.tried = Some(now);
                watch.frames = counter(&self.stats, stream).load(Ordering::Relaxed);
                watch.moved = now;
                watch.state = State::Playing;
                if stream == StreamName::OutputAudio {
                    self.unheard = true;
                }
                Some(Reopened::Opened {
                    stream,
                    buffer: self.streams.asked(stream).unwrap_or(0),
                    silent: now.saturating_duration_since(since),
                })
            }
            // a callback has the parts for a moment: not an attempt
            Err(Error::Held) => {
                let at = self.poll(now);
                self.watches[i].state = State::Down { at };
                None
            }
            Err(e) => {
                self.watches[i].tried = Some(now);
                if !self.failed() {
                    self.watches[i].state = State::Down {
                        at: now + self.config.retry,
                    };
                }
                Some(Reopened::Failed {
                    stream,
                    error: format!("{:#}", anyhow::Error::new(e)),
                    retry: self.config.retry,
                })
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
