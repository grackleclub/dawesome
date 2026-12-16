use std::sync::atomic::Ordering;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use tracing_subscriber::layer::SubscriberExt;

use super::{spawn, Reopen, Watchdog};
use crate::audio::{Error, Stats};
use crate::log::queue::{queue, Event};
use crate::spec::{Severity, WatchdogConfig};

/// A clock the test moves by hand.
#[derive(Clone)]
struct Clock(Arc<Mutex<Instant>>);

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

/// A stream whose first `held` reopens wait on its player, and whose
/// next `failures` fail.
#[derive(Default)]
struct Fake {
    /// opens that succeeded
    reopened: u32,
    held: u32,
    failures: u64,
    /// when each open was called
    opens: Vec<Instant>,
    /// how long each reopen takes on `clock`
    takes: Duration,
    /// how long each reopen takes in real time
    sleeps: Duration,
    clock: Option<Clock>,
    /// what `take` hands the watchdog to drop
    stalled: Option<Blocks>,
    buffer: Option<u32>,
    /// each size `resize` set
    sizes: Vec<u32>,
    /// the most frames the device takes
    most: Option<u32>,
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

    fn take(&mut self) -> Option<Option<Blocks>> {
        Some(self.stalled.take())
    }

    fn open(&mut self) -> Result<(), Error> {
        if let Some(clock) = &self.clock {
            self.opens.push(clock.now());
            clock.advance(self.takes);
        }
        std::thread::sleep(self.sleeps);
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

    fn resize(&mut self, frames: u32) -> u32 {
        let frames = self.most.map_or(frames, |most| frames.min(most));
        self.buffer = Some(frames);
        self.sizes.push(frames);
        frames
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
        buffer_strict: false,
        buffer_max: 1024,
    }
}

fn at48() -> Fake {
    Fake {
        buffer: Some(48),
        ..Fake::default()
    }
}

struct Harness {
    dog: Watchdog<Fake>,
    stats: Arc<Stats>,
    clock: Clock,
}

impl Harness {
    fn new(fake: Fake) -> Self {
        Self::configured(fake, config())
    }

    fn configured(mut fake: Fake, config: WatchdogConfig) -> Self {
        let clock = Clock(Arc::new(Mutex::new(Instant::now())));
        fake.clock = Some(clock.clone());
        let stats = Arc::new(Stats::default());
        // 8 buffers of 64 frames at 48 kHz: about 11 ms
        stats.buffer_frames.store(64, Ordering::Relaxed);
        let time = clock.clone();
        let dog = Watchdog::new(
            fake,
            Arc::clone(&stats),
            config,
            48_000,
            Box::new(move || time.now()),
        );
        Self { dog, stats, clock }
    }

    /// Check when the watchdog asks, until `done`.
    fn until(&mut self, mut done: impl FnMut(&Self) -> bool) {
        while !done(self) {
            let next = self.dog.check();
            self.clock.set(next);
        }
    }

    fn play(&self) {
        self.stats.frames.fetch_add(64, Ordering::Relaxed);
    }

    fn fake(&self) -> &Fake {
        &self.dog.stream
    }

    /// The time between each open and the next.
    fn gaps(&self) -> Vec<Duration> {
        self.fake().opens.windows(2).map(|w| w[1] - w[0]).collect()
    }
}

/// Every event `run` logs.
fn logged(run: impl FnOnce()) -> Vec<Event> {
    let (layer, mut events) = queue(65_536);
    tracing::subscriber::with_default(tracing_subscriber::registry().with(layer), run);
    events.drain().collect()
}

fn count(events: &[Event], severity: Severity) -> usize {
    events
        .iter()
        .filter(|event| event.severity == severity)
        .count()
}

fn has(event: &Event, field: &str) -> bool {
    event.fields.iter().any(|(key, _)| key == field)
}

#[test]
fn frames_that_stop_reopen_at_once_and_log_one_error() {
    let mut h = Harness::new(Fake::default());
    let events = logged(|| h.until(|h| h.fake().reopened == 1));
    assert_eq!(h.stats.snapshot().stalls, 1);
    assert_eq!(count(&events, Severity::Error), 1, "{events:?}");
    let stalled = events
        .iter()
        .find(|event| event.severity == Severity::Error)
        .unwrap();
    for field in ["device", "buffer_frames", "silent_ms"] {
        assert!(has(stalled, field), "{stalled:?}");
    }
    // logged on the open, before any frame
    let reopened: Vec<_> = events
        .iter()
        .filter(|event| event.severity == Severity::Info)
        .collect();
    assert_eq!(reopened.len(), 1, "{events:?}");
    for field in ["asked", "silent_ms"] {
        assert!(has(reopened[0], field), "{:?}", reopened[0]);
    }
}

#[test]
fn the_first_callback_after_a_reopen_names_the_actual_buffer() {
    let mut h = Harness::new(Fake::default());
    let events = logged(|| {
        h.until(|h| h.fake().reopened == 1);
        h.stats.buffer_frames.store(96, Ordering::Relaxed);
        h.play();
        h.dog.check();
        h.play();
        h.dog.check();
    });
    let named: Vec<_> = events
        .iter()
        .filter(|event| event.message == "output.audio buffer")
        .collect();
    assert_eq!(named.len(), 1, "{events:?}");
    assert!(has(named[0], "asked") && has(named[0], "actual"));
}

#[test]
fn frames_that_keep_advancing_never_reopen() {
    let mut h = Harness::new(Fake::default());
    let events = logged(|| {
        for _ in 0..100 {
            h.play();
            h.clock.advance(STALL / 2);
            h.dog.check();
        }
    });
    assert!(h.fake().opens.is_empty());
    assert_eq!(h.stats.snapshot().stalls, 0);
    assert_eq!(count(&events, Severity::Error), 0, "{events:?}");
}

#[test]
fn a_slow_reopen_whose_frames_start_late_is_not_stalled_again() {
    let fake = Fake {
        takes: Duration::from_millis(230),
        ..Fake::default()
    };
    let mut h = Harness::new(fake);
    let events = logged(|| {
        h.clock.advance(STALL);
        h.dog.check();
        assert_eq!(h.fake().reopened, 1);
        // frames start 100 ms after the open returned, then keep coming
        h.clock.advance(Duration::from_millis(100));
        h.dog.check();
        for _ in 0..100 {
            h.play();
            h.clock.advance(STALL / 2);
            h.dog.check();
        }
    });
    assert_eq!(h.fake().opens.len(), 1);
    assert_eq!(h.stats.snapshot().stalls, 1);
    assert_eq!(count(&events, Severity::Error), 1, "{events:?}");
}

#[test]
fn refused_opens_retry_at_a_fixed_interval_forever() {
    let fake = Fake {
        failures: 10_000,
        ..at48()
    };
    let config = WatchdogConfig {
        buffer_strict: true,
        ..config()
    };
    let mut h = Harness::configured(fake, config);
    let events = logged(|| h.until(|h| h.fake().reopened == 1));
    assert_eq!(h.fake().opens.len(), 10_001);
    assert!(h.gaps().iter().all(|&gap| gap == RETRY));
    assert_eq!(h.stats.snapshot().stalls, 1);
    // the stall and each refusal
    assert_eq!(count(&events, Severity::Error), 10_001);
    assert_eq!(count(&events, Severity::Debug), 10_001);
}

#[test]
fn a_stream_that_dies_after_each_reopen_waits_retry_and_steps_up() {
    let mut h = Harness::new(at48());
    let events = logged(|| h.until(|h| h.fake().opens.len() == 5));
    // never sooner than `retry` apart, however fast each one died
    assert!(h.gaps().iter().all(|&gap| gap == RETRY), "{:?}", h.gaps());
    // two stalls at each size
    assert_eq!(h.fake().sizes, [96, 192]);
    let steps: Vec<_> = events
        .iter()
        .filter(|event| event.message.contains("failed twice"))
        .map(|event| event.message.as_str())
        .collect();
    assert_eq!(
        steps,
        [
            "buffer 48 failed twice; reopening at 96",
            "buffer 96 failed twice; reopening at 192",
        ]
    );
}

#[test]
fn two_failures_at_a_size_step_up_however_far_apart() {
    let mut h = Harness::new(at48());
    h.until(|h| h.fake().reopened == 1);
    // an hour of sound, then a second stall
    for _ in 0..36_000 {
        h.play();
        h.clock.advance(Duration::from_millis(100));
        h.dog.check();
    }
    assert!(h.fake().sizes.is_empty());
    h.until(|h| h.fake().reopened == 2);
    assert_eq!(h.fake().sizes, [96]);
}

#[test]
fn buffer_strict_never_steps() {
    let config = WatchdogConfig {
        buffer_strict: true,
        ..config()
    };
    let mut h = Harness::configured(at48(), config);
    h.until(|h| h.fake().opens.len() == 20);
    assert!(h.fake().sizes.is_empty());
    assert_eq!(h.fake().buffer, Some(48));
}

#[test]
fn steps_stop_at_buffer_max_and_never_go_down() {
    let config = WatchdogConfig {
        buffer_max: 128,
        ..config()
    };
    let mut h = Harness::configured(at48(), config);
    h.until(|h| h.fake().opens.len() == 20);
    assert_eq!(h.fake().sizes, [96, 128]);
    assert!(h.gaps().iter().all(|&gap| gap == RETRY));
}

#[test]
fn the_devices_own_most_caps_a_step() {
    let fake = Fake {
        most: Some(64),
        ..at48()
    };
    let mut h = Harness::new(fake);
    h.until(|h| h.fake().opens.len() == 10);
    // the second asks again and finds the device's most
    assert_eq!(h.fake().sizes, [64, 64]);
    assert_eq!(h.fake().buffer, Some(64));
}

#[test]
fn strict_stalls_at_the_lesser_threshold() {
    let config = WatchdogConfig {
        strict: true,
        ..config()
    };
    let mut h = Harness::configured(Fake::default(), config);
    // 8 × 4800 frames at 48 kHz: 800 ms, against 200 ms
    h.stats.buffer_frames.store(4800, Ordering::Relaxed);
    h.clock.advance(STALL - Duration::from_millis(1));
    h.dog.check();
    assert!(h.fake().opens.is_empty());
    h.clock.advance(Duration::from_millis(1));
    h.dog.check();
    assert_eq!(h.fake().opens.len(), 1);
}

#[test]
fn lenient_stalls_at_the_greater_threshold() {
    let mut h = Harness::new(Fake::default());
    h.stats.buffer_frames.store(4800, Ordering::Relaxed);
    h.clock.advance(Duration::from_millis(799));
    h.dog.check();
    assert!(h.fake().opens.is_empty());
    h.clock.advance(Duration::from_millis(1));
    h.dog.check();
    assert_eq!(h.fake().opens.len(), 1);
}

#[test]
fn waiting_for_the_player_is_not_an_error() {
    let fake = Fake { held: 3, ..at48() };
    let mut h = Harness::new(fake);
    let events = logged(|| h.until(|h| h.fake().reopened == 1));
    // a callback at the asked size between looks
    let buffer = Duration::from_millis(1);
    assert_eq!(h.gaps(), [buffer, buffer, buffer]);
    assert_eq!(count(&events, Severity::Error), 1, "{events:?}");
}

#[test]
fn a_stalled_stream_whose_drop_blocks_does_not_block_the_reopen() {
    let (release, held) = mpsc::channel();
    let fake = Fake {
        stalled: Some(Blocks(held)),
        ..Fake::default()
    };
    let (done, finished) = mpsc::channel();
    // on its own thread, so a blocked drop fails the test instead of hanging it
    std::thread::spawn(move || {
        let mut h = Harness::new(fake);
        h.clock.advance(STALL);
        h.dog.check();
        let _ = done.send(h.fake().reopened);
    });
    let reopened = finished.recv_timeout(Duration::from_secs(5));
    let _ = release.send(());
    assert_eq!(reopened, Ok(1));
}

#[test]
fn a_slow_reopen_never_blocks_the_thread_that_started_it() {
    let config = WatchdogConfig {
        threshold: Duration::from_millis(20),
        ..config()
    };
    let stats = Arc::new(Stats::default());
    // every reopen takes a second
    let open = || {
        Ok(Fake {
            sleeps: Duration::from_secs(1),
            ..Fake::default()
        })
    };
    let begun = Instant::now();
    let running = spawn(open, Arc::clone(&stats), config, 48_000).unwrap();
    // past the threshold, so the output thread is inside its slow reopen
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(stats.snapshot().stalls, 1);
    drop(running);
    assert!(
        begun.elapsed() < Duration::from_millis(500),
        "{:?}",
        begun.elapsed()
    );
}

#[test]
fn a_first_open_that_fails_is_returned() {
    let open = || Err::<Fake, _>(Error::NoDevice);
    let opened = spawn(open, Arc::new(Stats::default()), config(), 48_000);
    assert!(matches!(opened, Err(Error::NoDevice)));
}
