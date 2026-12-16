use std::sync::atomic::Ordering;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use tracing_subscriber::layer::SubscriberExt;

use super::{Reopen, Watchdog};
use crate::audio::{Error, Stats};
use crate::log::queue::{queue, Event};
use crate::spec::{OutputAudioConfig, Severity};

/// A stream whose first `held` reopens wait on its player, and whose
/// next `failures` fail.
#[derive(Default)]
struct Fake {
    reopened: u32,
    held: u32,
    failures: u32,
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

fn watchdog(fake: Fake, start: Instant) -> (Watchdog<Fake>, Arc<Stats>) {
    let stats = Arc::new(Stats::default());
    // 8 buffers of 64 frames at 48 kHz is under the floor
    stats.buffer_frames.store(64, Ordering::Relaxed);
    let config = OutputAudioConfig {
        stall: STALL,
        stall_buffers: 8,
        retry: Duration::from_secs(5),
    };
    let watchdog = Watchdog::new(fake, Arc::clone(&stats), config, 48_000, start);
    (watchdog, stats)
}

/// Every event `run` logs.
fn logged(run: impl FnOnce()) -> Vec<Event> {
    let (layer, mut events) = queue(64);
    tracing::subscriber::with_default(tracing_subscriber::registry().with(layer), run);
    events.drain().collect()
}

fn errors(events: &[Event]) -> usize {
    events
        .iter()
        .filter(|event| event.severity == Severity::Error)
        .count()
}

#[test]
fn frames_that_stop_reopen_once_and_log_one_error() {
    let start = Instant::now();
    let (mut dog, stats) = watchdog(Fake::default(), start);
    stats.frames.store(64, Ordering::Relaxed);
    let events = logged(|| {
        dog.check(start);
        // still under the threshold
        dog.check(start + STALL / 2);
        dog.check(start + STALL);
        // inside the next window, the reopen not yet called again
        dog.check(start + STALL + STALL / 2);
    });
    assert_eq!(dog.stream.reopened, 1);
    assert_eq!(stats.snapshot().stalls, 1);
    assert_eq!(errors(&events), 1, "{events:?}");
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
    assert_eq!(errors(&events), 0, "{events:?}");
}

#[test]
fn a_failed_reopen_retries_with_backoff() {
    let start = Instant::now();
    let fake = Fake {
        failures: 2,
        ..Fake::default()
    };
    let (mut dog, stats) = watchdog(fake, start);
    let mut retries = Vec::new();
    logged(|| {
        let mut at = start + STALL;
        // the stall, two failures, then the reopen that holds
        for _ in 0..3 {
            let next = dog.check(at);
            retries.push(next - at);
            at = next;
        }
    });
    assert_eq!(dog.stream.reopened, 1);
    assert_eq!(dog.stream.failures, 0);
    assert_eq!(stats.snapshot().stalls, 1);
    assert_eq!(retries, [STALL, STALL * 2, STALL]);
}

#[test]
fn a_long_buffer_waits_longer_than_the_floor() {
    let start = Instant::now();
    let (mut dog, stats) = watchdog(Fake::default(), start);
    // 8 × 4800 frames at 48 kHz: 800 ms
    stats.buffer_frames.store(4800, Ordering::Relaxed);
    dog.check(start + Duration::from_millis(500));
    assert_eq!(dog.stream.reopened, 0);
    dog.check(start + Duration::from_millis(800));
    assert_eq!(dog.stream.reopened, 1);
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

#[test]
fn waiting_for_the_player_is_not_an_error() {
    let start = Instant::now();
    let fake = Fake {
        held: 3,
        ..Fake::default()
    };
    let (mut dog, _stats) = watchdog(fake, start);
    let mut waits = Vec::new();
    let events = logged(|| {
        let mut at = start + STALL;
        for _ in 0..4 {
            let next = dog.check(at);
            waits.push(next - at);
            at = next;
        }
    });
    assert_eq!(dog.stream.reopened, 1);
    assert_eq!(errors(&events), 1, "{events:?}");
    // one 64-frame buffer at 48 kHz between looks, then the stall window
    let buffer = Duration::from_secs_f64(64.0 / 48_000.0);
    assert_eq!(waits, [buffer, buffer, buffer, STALL]);
}
