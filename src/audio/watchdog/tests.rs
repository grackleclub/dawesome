use std::sync::atomic::Ordering;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use super::{
    spawn, spawn_with, step, Acted, Action, Counters, Reopen, Reopened, Seen, State, Step, Watchdog,
};
use crate::audio::{Error, Stats};
use crate::spec::{BufferConfig, StreamName, WatchdogConfig};

mod decide;
mod fallback;
mod retries;
mod stalls;

const OUTPUT: StreamName = StreamName::OutputAudio;
const INPUT: StreamName = StreamName::InputAudio;

/// A clock the test moves by hand. On the watchdog's own thread, waiting
/// moves it straight to the time waited for.
#[derive(Clone)]
struct Clock(Arc<Mutex<Instant>>);

impl super::Clock for Clock {
    fn now(&self) -> Instant {
        Clock::now(self)
    }

    fn wait_until(&self, at: Instant) {
        let mut now = self.0.lock().unwrap();
        *now = (*now).max(at);
        drop(now);
        std::thread::yield_now();
    }
}

impl Clock {
    fn now(&self) -> Instant {
        *self.0.lock().unwrap()
    }

    fn set(&self, at: Instant) {
        *self.0.lock().unwrap() = at;
    }

    fn advance(&self, by: Duration) {
        *self.0.lock().unwrap() += by;
    }
}

/// Streams whose first `held` reopens find their parts locked, and whose
/// next `failures` are refused.
#[derive(Default)]
struct Fake {
    input: bool,
    held: u32,
    failures: u64,
    /// each stream taken down
    taken: Vec<StreamName>,
    /// each open, and when it was called
    opens: Vec<(StreamName, Instant)>,
    /// each open, and the size it asked for
    sized: Vec<(StreamName, Option<u32>)>,
    /// opens that succeeded
    reopened: u32,
    /// how long each reopen takes on `clock`
    takes: Duration,
    /// what each reopen waits on before it opens: a message, or the
    /// sender going
    gate: Option<mpsc::Receiver<()>>,
    clock: Option<Clock>,
    /// what taking the output hands the watchdog to drop
    stalled: Option<Blocks>,
    buffer: Option<u32>,
    /// each size `resize` set
    sizes: Vec<u32>,
    /// the most frames the device takes
    most: Option<u32>,
    /// each open, in order with what a test's step hears
    journal: Arc<Mutex<Vec<&'static str>>>,
}

/// Its drop waits for a message, or for the sender to go.
struct Blocks(mpsc::Receiver<()>);

impl Drop for Blocks {
    fn drop(&mut self) {
        let _ = self.0.recv();
    }
}

impl Reopen for Fake {
    type Stream = Option<Blocks>;

    fn input(&self) -> bool {
        self.input
    }

    fn take(&mut self, stream: StreamName) -> Option<Option<Blocks>> {
        self.taken.push(stream);
        Some(match stream {
            OUTPUT => self.stalled.take(),
            _ => None,
        })
    }

    fn open(&mut self, stream: StreamName) -> Result<(), Error> {
        self.journal.lock().unwrap().push("open");
        self.sized.push((stream, self.buffer));
        if let Some(clock) = &self.clock {
            self.opens.push((stream, clock.now()));
            clock.advance(self.takes);
        }
        if let Some(gate) = &self.gate {
            let _ = gate.recv();
        }
        if self.held > 0 {
            self.held -= 1;
            return Err(Error::Held);
        }
        if self.failures > 0 {
            self.failures -= 1;
            return Err(Error::NoDevice);
        }
        self.reopened += 1;
        Ok(())
    }

    fn device(&self) -> &str {
        "fake"
    }

    fn buffer(&self) -> Option<u32> {
        self.buffer
    }

    fn asked(&self, _: StreamName) -> Option<u32> {
        self.buffer
    }

    fn fit(&self, frames: u32) -> u32 {
        self.most.map_or(frames, |most| frames.min(most))
    }

    fn resize(&mut self, frames: u32) {
        self.buffer = Some(frames);
        self.sizes.push(frames);
    }
}

const STALL: Duration = Duration::from_millis(200);
const RETRY: Duration = Duration::from_millis(500);

fn config() -> WatchdogConfig {
    WatchdogConfig {
        threshold: STALL,
        threshold_buffers: 8,
        strict: false,
        retry: RETRY,
    }
}

/// 48 frames, and the default doubling to 1024.
fn buffer() -> BufferConfig {
    doubling(Some(48), 1024)
}

/// Doubling from `size` up to `max`, as the default `fallback` bakes.
fn doubling(size: Option<u32>, max: u32) -> BufferConfig {
    BufferConfig {
        size,
        fixed: false,
        max,
        steps: (0..=max)
            .map(|n| if n > 0 && 2 * n <= max { 2 * n } else { 0 })
            .collect(),
    }
}

fn at48() -> Fake {
    Fake {
        buffer: Some(48),
        ..Fake::default()
    }
}

/// What the watchdog decided, or how a reopen went, in order.
#[derive(Debug, PartialEq)]
enum Event {
    Did(Action),
    Got(Reopened),
}

struct Harness {
    dog: Watchdog<Fake>,
    stats: Arc<Stats>,
    clock: Clock,
    events: Vec<Event>,
}

impl Harness {
    fn new(fake: Fake) -> Self {
        Self::configured(fake, config(), buffer())
    }

    fn configured(mut fake: Fake, config: WatchdogConfig, buffer: BufferConfig) -> Self {
        let clock = Clock(Arc::new(Mutex::new(Instant::now())));
        fake.clock = Some(clock.clone());
        let stats = Arc::new(Stats::default());
        // the first callback got what was asked, or 64 for the platform;
        // 8 such buffers at 48 kHz are well under the threshold
        stats
            .buffer_frames
            .store(fake.buffer.unwrap_or(64), Ordering::Relaxed);
        let time = clock.clone();
        let dog = Watchdog::new(
            fake,
            Arc::clone(&stats),
            config,
            buffer,
            48_000,
            Box::new(move || time.now()),
        );
        Self {
            dog,
            stats,
            clock,
            events: Vec::new(),
        }
    }

    /// Act on each decision, as the watchdog's thread does, until it
    /// would wait; returns until when.
    fn check(&mut self) -> Instant {
        let seen = std::cell::RefCell::new(Vec::new());
        let at = loop {
            let next = step(
                &mut self.dog,
                |action| seen.borrow_mut().push(Event::Did(action.clone())),
                |reopened| seen.borrow_mut().push(Event::Got(reopened.clone())),
            );
            if let Some(at) = next {
                break at;
            }
        };
        self.events.extend(seen.into_inner());
        at
    }

    /// Check when the watchdog asks, until `done`.
    fn until(&mut self, mut done: impl FnMut(&Self) -> bool) {
        while !done(self) {
            let next = self.check();
            self.clock.set(next);
        }
    }

    fn play(&self) {
        self.stats.frames.fetch_add(64, Ordering::Relaxed);
    }

    fn hear(&self) {
        self.stats.input_frames.fetch_add(64, Ordering::Relaxed);
    }

    fn fake(&self) -> &Fake {
        &self.dog.streams
    }

    fn opened(&self, stream: StreamName) -> usize {
        self.fake()
            .opens
            .iter()
            .filter(|(s, _)| *s == stream)
            .count()
    }

    /// The time between each output open and the next.
    fn gaps(&self) -> Vec<Duration> {
        let at: Vec<_> = self
            .fake()
            .opens
            .iter()
            .filter(|(s, _)| *s == OUTPUT)
            .map(|(_, at)| *at)
            .collect();
        at.windows(2).map(|w| w[1] - w[0]).collect()
    }
}

/// What the watchdog decided while `run` runs.
fn logged(h: &mut Harness, run: impl FnOnce(&mut Harness)) -> Vec<Event> {
    h.events.clear();
    run(h);
    std::mem::take(&mut h.events)
}

/// The stalls, fall backs, and refused reopens.
fn failures(events: &[Event]) -> usize {
    events
        .iter()
        .filter(|event| {
            matches!(
                event,
                Event::Did(Action::Stalled { .. } | Action::FallBack { .. })
                    | Event::Got(Reopened::Failed { .. })
            )
        })
        .count()
}

fn stalls(events: &[Event], on: StreamName) -> Vec<&Event> {
    events
        .iter()
        .filter(
            |event| matches!(event, Event::Did(Action::Stalled { stream, .. }) if *stream == on),
        )
        .collect()
}

/// Each size `on` reopened at.
fn reopens(events: &[Event], on: StreamName) -> Vec<u32> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Got(Reopened::Opened { stream, buffer, .. }) if *stream == on => Some(*buffer),
            _ => None,
        })
        .collect()
}

fn steps(events: &[Event]) -> Vec<&Event> {
    events
        .iter()
        .filter(|event| matches!(event, Event::Did(Action::FallBack { .. })))
        .collect()
}

fn ignored(events: &[Event]) -> Vec<&Event> {
    events
        .iter()
        .filter(|event| matches!(event, Event::Did(Action::Ignored { .. })))
        .collect()
}
