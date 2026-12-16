use std::sync::atomic::Ordering;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use super::{spawn, Event, Reopen, Watchdog};
use crate::audio::{Error, Stats};
use crate::spec::{BufferConfig, Severity, StreamName, WatchdogConfig};

const OUTPUT: StreamName = StreamName::OutputAudio;
const INPUT: StreamName = StreamName::InputAudio;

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
    /// how long each reopen takes in real time
    sleeps: Duration,
    clock: Option<Clock>,
    /// what taking the output hands the watchdog to drop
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
        self.sized.push((stream, self.buffer));
        if let Some(clock) = &self.clock {
            self.opens.push((stream, clock.now()));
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

    fn asked(&self, _: StreamName) -> Option<u32> {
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

struct Harness {
    dog: Watchdog<Fake>,
    stats: Arc<Stats>,
    clock: Clock,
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

/// Every event `run` emits.
fn logged(run: impl FnOnce()) -> Vec<Event> {
    crate::log::captured(run)
}

/// The events that log as errors.
fn errors(events: &[Event]) -> usize {
    events
        .iter()
        .filter(|event| {
            matches!(
                event,
                Event::Stalled { .. } | Event::SteppedUp { .. } | Event::ReopenFailed { .. }
            )
        })
        .count()
}

fn stalls(events: &[Event], on: StreamName) -> Vec<&Event> {
    events
        .iter()
        .filter(|event| matches!(event, Event::Stalled { stream, .. } if *stream == on))
        .collect()
}

/// Each size `on` reopened at.
fn reopens(events: &[Event], on: StreamName) -> Vec<u32> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Reopened { stream, buffer, .. } if *stream == on => Some(*buffer),
            _ => None,
        })
        .collect()
}

fn steps(events: &[Event]) -> Vec<&Event> {
    events
        .iter()
        .filter(|event| matches!(event, Event::SteppedUp { .. }))
        .collect()
}

fn ignored(events: &[Event]) -> Vec<&Event> {
    events
        .iter()
        .filter(|event| matches!(event, Event::Ignored { .. }))
        .collect()
}

#[test]
fn frames_that_stop_reopen_at_once_and_log_one_error() {
    let mut h = Harness::new(Fake::default());
    let events = logged(|| h.until(|h| h.fake().reopened == 1));
    assert_eq!(h.stats.snapshot().stalls, 1);
    assert_eq!(errors(&events), 1, "{events:?}");
    assert_eq!(
        stalls(&events, OUTPUT),
        [&Event::Stalled {
            stream: OUTPUT,
            device: "fake".to_string(),
            buffer: 64,
            silent: STALL,
        }]
    );
    // logged on the open, before any frame
    assert_eq!(reopens(&events, OUTPUT), [0], "{events:?}");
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
    let measured: Vec<_> = events
        .iter()
        .filter(|event| matches!(event, Event::Measured { .. }))
        .collect();
    // the first open's, then the reopen's
    assert_eq!(measured.len(), 2, "{events:?}");
    assert_eq!(
        measured[1],
        &Event::Measured {
            device: "fake".to_string(),
            wanted: 0,
            got: 96,
        }
    );
}

#[test]
fn frames_that_keep_advancing_never_reopen() {
    let fake = Fake {
        input: true,
        ..Fake::default()
    };
    let mut h = Harness::new(fake);
    let events = logged(|| {
        for _ in 0..100 {
            h.play();
            h.hear();
            h.clock.advance(STALL / 2);
            h.dog.check();
        }
    });
    assert!(h.fake().opens.is_empty());
    assert_eq!(h.stats.snapshot().stalls, 0);
    assert_eq!(errors(&events), 0, "{events:?}");
}

#[test]
fn an_input_that_stalls_is_reopened_alone() {
    let fake = Fake {
        input: true,
        ..Fake::default()
    };
    let mut h = Harness::new(fake);
    let events = logged(|| {
        while h.opened(INPUT) == 0 {
            h.play();
            h.clock.advance(STALL / 4);
            h.dog.check();
        }
    });
    assert_eq!(h.opened(OUTPUT), 0);
    assert_eq!(h.fake().taken, [INPUT]);
    assert_eq!(stalls(&events, INPUT).len(), 1, "{events:?}");
    assert_eq!(reopens(&events, INPUT).len(), 1, "{events:?}");
    assert!(stalls(&events, OUTPUT).is_empty(), "{events:?}");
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
    assert_eq!(errors(&events), 1, "{events:?}");
}

#[test]
fn refused_opens_retry_at_a_fixed_interval_forever() {
    let fake = Fake {
        failures: 10_000,
        ..at48()
    };
    let buffer = BufferConfig {
        fixed: true,
        ..buffer()
    };
    let mut h = Harness::configured(fake, config(), buffer);
    let events = logged(|| h.until(|h| h.fake().reopened == 1));
    assert_eq!(h.fake().opens.len(), 10_001);
    assert!(h.gaps().iter().all(|&gap| gap == RETRY));
    assert_eq!(h.stats.snapshot().stalls, 1);
    // the stall and each refusal
    assert_eq!(errors(&events), 10_001);
    let attempts = events
        .iter()
        .filter(|event| matches!(event, Event::Reopening { .. }))
        .count();
    assert_eq!(attempts, 10_001);
    let refused = events
        .iter()
        .find(|event| matches!(event, Event::ReopenFailed { .. }));
    assert!(
        matches!(
            refused,
            Some(Event::ReopenFailed {
                stream: OUTPUT,
                retry: RETRY,
                ..
            })
        ),
        "{refused:?}"
    );
}

#[test]
fn a_stream_that_dies_after_each_reopen_waits_retry_and_steps_up() {
    let mut h = Harness::new(at48());
    let events = logged(|| h.until(|h| h.fake().opens.len() == 5));
    // never sooner than `retry_ms` apart, however fast each one died
    assert!(h.gaps().iter().all(|&gap| gap == RETRY), "{:?}", h.gaps());
    // two stalls at each size
    assert_eq!(h.fake().sizes, [96, 192]);
    let steps = steps(&events);
    assert_eq!(steps.len(), 2, "{events:?}");
    assert_eq!(
        steps[0],
        &Event::SteppedUp {
            device: "fake".to_string(),
            attempt: 2,
            current: 48,
            next: 96,
        }
    );
}

#[test]
fn a_step_up_reopens_both_streams() {
    let fake = Fake {
        input: true,
        ..at48()
    };
    let mut h = Harness::new(fake);
    let events = logged(|| {
        // the input keeps hearing; only the output stalls
        while h.fake().sizes.is_empty() || h.opened(INPUT) == 0 {
            h.hear();
            let next = h.dog.check();
            h.clock.set(next);
        }
    });
    assert_eq!(h.fake().sizes, [96]);
    assert!(h.fake().taken.contains(&INPUT));
    assert_eq!(h.opened(INPUT), 1);
    assert_eq!(steps(&events).len(), 1, "{events:?}");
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
fn fixed_never_steps() {
    let buffer = BufferConfig {
        fixed: true,
        ..buffer()
    };
    let mut h = Harness::configured(at48(), config(), buffer);
    h.until(|h| h.fake().opens.len() == 20);
    assert!(h.fake().sizes.is_empty());
    assert_eq!(h.fake().buffer, Some(48));
}

#[test]
fn steps_stop_at_the_top_of_the_ladder_and_never_go_down() {
    let buffer = doubling(Some(48), 128);
    let mut h = Harness::configured(at48(), config(), buffer);
    h.until(|h| h.fake().opens.len() == 20);
    assert_eq!(h.fake().sizes, [96]);
    assert!(h.gaps().iter().all(|&gap| gap == RETRY));
}

#[test]
fn a_platform_size_steps_from_the_size_it_got() {
    // no size asked; the first callback got 64
    let mut h = Harness::configured(Fake::default(), config(), doubling(None, 1024));
    h.until(|h| !h.fake().sizes.is_empty());
    assert_eq!(h.fake().sizes, [128]);
}

#[test]
fn a_fixed_platform_size_never_steps() {
    let buffer = BufferConfig {
        fixed: true,
        ..doubling(None, 1024)
    };
    let mut h = Harness::configured(Fake::default(), config(), buffer);
    h.until(|h| h.fake().opens.len() == 10);
    assert!(h.fake().sizes.is_empty());
    assert_eq!(h.fake().buffer, None);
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
    let mut h = Harness::configured(Fake::default(), config, buffer());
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
fn waiting_for_the_parts_is_not_an_error() {
    let fake = Fake { held: 3, ..at48() };
    let mut h = Harness::new(fake);
    let events = logged(|| h.until(|h| h.fake().reopened == 1));
    // a callback at the asked size between looks
    let buffer = Duration::from_millis(1);
    assert_eq!(h.gaps(), [buffer, buffer, buffer]);
    assert_eq!(errors(&events), 1, "{events:?}");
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
    let running = spawn(open, Arc::clone(&stats), config, buffer(), 48_000).unwrap();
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
    let opened = spawn(open, Arc::new(Stats::default()), config(), buffer(), 48_000);
    assert!(matches!(opened, Err(Error::NoDevice)));
}

#[test]
fn whether_the_input_opened_is_returned() {
    let open = || {
        Ok(Fake {
            input: true,
            ..Fake::default()
        })
    };
    let running = spawn(open, Arc::new(Stats::default()), config(), buffer(), 48_000).unwrap();
    assert!(running.input);
}

#[test]
fn a_stall_after_a_reopen_names_the_size_it_opened_at() {
    let fake = Fake {
        buffer: Some(32),
        ..Fake::default()
    };
    let mut h = Harness::new(fake);
    let events = logged(|| h.until(|h| h.fake().opens.len() == 2));
    let buffers: Vec<u32> = stalls(&events, OUTPUT)
        .iter()
        .filter_map(|event| match event {
            Event::Stalled { buffer, .. } => Some(*buffer),
            _ => None,
        })
        .collect();
    // the first callback's size, then, with no callback since the reopen,
    // the size it opened at rather than 0
    assert_eq!(buffers, [32, 32]);
}

#[test]
fn each_step_reopens_both_streams_at_the_new_size_and_never_lower() {
    let fake = Fake {
        input: true,
        buffer: Some(32),
        ..Fake::default()
    };
    let buffer = doubling(Some(32), 1024);
    let mut h = Harness::configured(fake, config(), buffer);
    let events = logged(|| {
        // the input keeps hearing; only the output stalls
        while h.opened(INPUT) < 2 || h.opened(OUTPUT) < 4 {
            h.hear();
            let next = h.dog.check();
            h.clock.set(next);
        }
    });
    assert_eq!(h.fake().sizes, [64, 128]);
    let opened = |stream| -> Vec<_> {
        h.fake()
            .sized
            .iter()
            .filter(|(s, _)| *s == stream)
            .map(|(_, size)| size.unwrap())
            .collect()
    };
    // a failure at 32, a step to 64 for both, a failure at 64, a step to 128
    assert_eq!(opened(OUTPUT), [32, 64, 64, 128]);
    assert_eq!(opened(INPUT), [64, 128]);
    let all: Vec<_> = h
        .fake()
        .sized
        .iter()
        .map(|(_, size)| size.unwrap())
        .collect();
    assert!(all.windows(2).all(|w| w[0] <= w[1]), "{all:?}");
    assert_eq!(reopens(&events, INPUT), [64, 128]);
    assert_eq!(reopens(&events, OUTPUT), [32, 64, 64, 128]);
}

/// A stream at 48 whose first callback after its first reopen has
/// `got` frames, and which then stalls until `opens` opens.
fn first_callback_has(actual: u32, opens: usize) -> (Harness, Vec<Event>) {
    let mut h = Harness::new(at48());
    let events = logged(|| {
        h.until(|h| h.fake().reopened == 1);
        h.stats.buffer_frames.store(actual, Ordering::Relaxed);
        h.play();
        h.dog.check();
        h.until(|h| h.fake().opens.len() == opens);
    });
    (h, events)
}

#[test]
fn a_size_the_device_ignores_is_not_stepped_and_warns_once() {
    let (h, events) = first_callback_has(480, 12);
    assert!(h.fake().sizes.is_empty());
    assert_eq!(
        ignored(&events),
        [&Event::Ignored {
            device: "fake".to_string(),
            wanted: 48,
            got: 480,
        }]
    );
}

#[test]
fn a_size_the_device_honours_steps_as_before() {
    let (h, events) = first_callback_has(48, 6);
    assert_eq!(h.fake().sizes[0], 96);
    assert!(ignored(&events).is_empty(), "{events:?}");
}

#[test]
fn stepping_resumes_once_a_reopen_honours_the_size() {
    let (mut h, _) = first_callback_has(480, 6);
    assert!(h.fake().sizes.is_empty());
    h.until(|h| h.fake().reopened == 7);
    h.stats.buffer_frames.store(48, Ordering::Relaxed);
    h.play();
    h.dog.check();
    h.until(|h| !h.fake().sizes.is_empty());
    assert_eq!(h.fake().sizes, [96]);
}

#[test]
fn each_event_logs_at_its_level_and_stream() {
    let device = || "fake".to_string();
    let cases = [
        (
            Event::Stalled {
                stream: INPUT,
                device: device(),
                buffer: 32,
                silent: Duration::from_micros(200_079),
            },
            Severity::Error,
            "input.audio",
            vec![
                ("device", "fake"),
                ("buffer", "32"),
                ("silent_ms", "200.079"),
            ],
        ),
        (
            Event::SteppedUp {
                device: device(),
                attempt: 2,
                current: 32,
                next: 64,
            },
            Severity::Error,
            "output.audio",
            vec![
                ("device", "fake"),
                ("attempt", "2"),
                ("buffer_current", "32"),
                ("buffer_next", "64"),
            ],
        ),
        (
            Event::Ignored {
                device: device(),
                wanted: 48,
                got: 480,
            },
            Severity::Warn,
            "output.audio",
            vec![("device", "fake"), ("wanted", "48"), ("got", "480")],
        ),
        (
            Event::Reopening {
                stream: OUTPUT,
                device: device(),
            },
            Severity::Debug,
            "output.audio",
            vec![("device", "fake")],
        ),
        (
            Event::Reopened {
                stream: INPUT,
                device: device(),
                buffer: 128,
                silent: Duration::from_millis(223),
            },
            Severity::Info,
            "input.audio",
            vec![
                ("device", "fake"),
                ("buffer", "128"),
                ("silent_ms", "223.0"),
            ],
        ),
        (
            Event::ReopenFailed {
                stream: OUTPUT,
                device: device(),
                error: "gone".to_string(),
                retry: RETRY,
            },
            Severity::Error,
            "output.audio",
            vec![("device", "fake"), ("error", "gone"), ("retry_ms", "500.0")],
        ),
    ];
    for (event, severity, target, fields) in cases {
        let traced = crate::log::traced(|| crate::log::Log::log(&event));
        assert_eq!(traced.len(), 1, "{event:?}");
        assert_eq!(
            (traced[0].severity, traced[0].target.as_str()),
            (severity, target)
        );
        let got: Vec<(&str, &str)> = traced[0]
            .fields
            .iter()
            .map(|(key, value)| (key.as_str(), value.trim_matches('"')))
            .collect();
        assert_eq!(got, fields, "{event:?}");
    }
}
