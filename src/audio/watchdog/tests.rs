use std::sync::atomic::Ordering;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use tracing_subscriber::layer::SubscriberExt;

use super::{Reopen, Watchdog};
use crate::audio::{Error, Stats};
use crate::log::queue::{queue, Event};
use crate::spec::{Severity, WatchdogConfig};

/// A stream whose first `held` reopens wait on its player, and whose
/// next `failures` fail.
#[derive(Default)]
struct Fake {
    reopened: u32,
    held: u32,
    failures: u64,
    /// what `take` hands the watchdog to drop
    stalled: Option<Blocks>,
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
}

const STALL: Duration = Duration::from_millis(200);
const RETRY_MAX: Duration = Duration::from_secs(3);

fn config() -> WatchdogConfig {
    WatchdogConfig {
        threshold: STALL,
        threshold_buffers: 8,
        strict: false,
        retry_min: STALL,
        retry_max: RETRY_MAX,
    }
}

fn watchdog(fake: Fake, start: Instant) -> (Watchdog<Fake>, Arc<Stats>) {
    configured(fake, start, config())
}

fn configured(fake: Fake, start: Instant, config: WatchdogConfig) -> (Watchdog<Fake>, Arc<Stats>) {
    let stats = Arc::new(Stats::default());
    // 8 buffers of 64 frames at 48 kHz: about 11 ms
    stats.buffer_frames.store(64, Ordering::Relaxed);
    let watchdog = Watchdog::new(fake, Arc::clone(&stats), config, 48_000, start);
    (watchdog, stats)
}

/// Every event `run` logs.
fn logged(run: impl FnOnce()) -> Vec<Event> {
    let (layer, mut events) = queue(32_768);
    tracing::subscriber::with_default(tracing_subscriber::registry().with(layer), run);
    events.drain().collect()
}

fn count(events: &[Event], severity: Severity) -> usize {
    events
        .iter()
        .filter(|event| event.severity == severity)
        .count()
}

/// The wait after each of `checks` checks from `at`, each made when the
/// one before asked.
fn waits(dog: &mut Watchdog<Fake>, mut at: Instant, checks: usize) -> Vec<Duration> {
    (0..checks)
        .map(|_| {
            let next = dog.check(at);
            let wait = next - at;
            at = next;
            wait
        })
        .collect()
}

#[test]
fn frames_that_stop_reopen_once_and_log_one_error() {
    let start = Instant::now();
    let (mut dog, stats) = watchdog(Fake::default(), start);
    stats.frames.store(64, Ordering::Relaxed);
    let events = logged(|| {
        dog.check(start);
        dog.check(start + STALL / 2);
        dog.check(start + STALL);
        // inside the next window
        dog.check(start + STALL + STALL / 2);
    });
    assert_eq!(dog.stream.reopened, 1);
    assert_eq!(stats.snapshot().stalls, 1);
    assert_eq!(count(&events, Severity::Error), 1, "{events:?}");
    let error = events
        .iter()
        .find(|event| event.severity == Severity::Error)
        .unwrap();
    for field in ["device", "buffer_frames", "silent_ms"] {
        assert!(
            error.fields.iter().any(|(key, _)| key == field),
            "{error:?}"
        );
    }
}

#[test]
fn frames_that_keep_advancing_never_reopen() {
    let start = Instant::now();
    let (mut dog, stats) = watchdog(Fake::default(), start);
    let events = logged(|| {
        for tick in 1..100u32 {
            stats.frames.fetch_add(64, Ordering::Relaxed);
            dog.check(start + STALL / 2 * tick);
        }
    });
    assert_eq!(dog.stream.reopened, 0);
    assert_eq!(stats.snapshot().stalls, 0);
    assert_eq!(count(&events, Severity::Error), 0, "{events:?}");
}

#[test]
fn backoff_doubles_from_retry_min_and_caps_at_retry_max() {
    let start = Instant::now();
    let fake = Fake {
        failures: 8,
        ..Fake::default()
    };
    let (mut dog, _stats) = watchdog(fake, start);
    let waits = waits(&mut dog, start + STALL, 9);
    let ms = |ms| Duration::from_millis(ms);
    // the stall, eight failures, then the reopen that holds
    assert_eq!(
        waits,
        [
            ms(200),
            ms(400),
            ms(800),
            ms(1600),
            RETRY_MAX,
            RETRY_MAX,
            RETRY_MAX,
            RETRY_MAX,
            STALL,
        ]
    );
    assert_eq!(dog.stream.reopened, 1);
}

#[test]
fn retries_never_give_up_and_log_every_failure() {
    let start = Instant::now();
    let fake = Fake {
        failures: 10_000,
        ..Fake::default()
    };
    let (mut dog, stats) = watchdog(fake, start);
    let events = logged(|| {
        waits(&mut dog, start + STALL, 10_001);
    });
    assert_eq!(dog.stream.failures, 0);
    assert_eq!(dog.stream.reopened, 1);
    assert_eq!(stats.snapshot().stalls, 1);
    // the stall and each failure are errors; each attempt is debug
    assert_eq!(count(&events, Severity::Error), 10_001);
    assert_eq!(count(&events, Severity::Debug), 10_001);
    let reopened: Vec<_> = events
        .iter()
        .filter(|event| event.severity == Severity::Info)
        .collect();
    assert_eq!(reopened.len(), 1);
    assert!(
        reopened[0].fields.iter().any(|(key, _)| key == "silent_ms"),
        "{:?}",
        reopened[0]
    );
}

#[test]
fn strict_stalls_at_the_lesser_threshold() {
    let start = Instant::now();
    let config = WatchdogConfig {
        strict: true,
        ..config()
    };
    let (mut dog, stats) = configured(Fake::default(), start, config);
    // 8 × 4800 frames at 48 kHz: 800 ms, against 200 ms
    stats.buffer_frames.store(4800, Ordering::Relaxed);
    dog.check(start + STALL - Duration::from_millis(1));
    assert_eq!(dog.stream.reopened, 0);
    dog.check(start + STALL);
    assert_eq!(dog.stream.reopened, 1);
}

#[test]
fn lenient_stalls_at_the_greater_threshold() {
    let start = Instant::now();
    let (mut dog, stats) = watchdog(Fake::default(), start);
    stats.buffer_frames.store(4800, Ordering::Relaxed);
    dog.check(start + Duration::from_millis(799));
    assert_eq!(dog.stream.reopened, 0);
    dog.check(start + Duration::from_millis(800));
    assert_eq!(dog.stream.reopened, 1);
}

#[test]
fn waiting_for_the_player_is_not_an_error() {
    let start = Instant::now();
    let fake = Fake {
        held: 3,
        ..Fake::default()
    };
    let (mut dog, _stats) = watchdog(fake, start);
    let mut seen = Vec::new();
    let events = logged(|| seen = waits(&mut dog, start + STALL, 4));
    assert_eq!(dog.stream.reopened, 1);
    assert_eq!(count(&events, Severity::Error), 1, "{events:?}");
    // a buffer between looks, then the stall window
    let buffer = Duration::from_secs_f64(64.0 / 48_000.0);
    assert_eq!(seen, [buffer, buffer, buffer, STALL]);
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
        let start = Instant::now();
        let (mut dog, _stats) = watchdog(fake, start);
        dog.check(start + STALL);
        let _ = done.send(dog.stream.reopened);
    });
    let reopened = finished.recv_timeout(Duration::from_secs(5));
    let _ = release.send(());
    assert_eq!(reopened, Ok(1));
}
