use super::*;

#[test]
fn frames_that_stop_reopen_at_once_with_one_failure() {
    let mut h = Harness::new(Fake::default());
    let events = logged(&mut h, |h| h.until(|h| h.fake().reopened == 1));
    assert_eq!(h.stats.snapshot().stalls, 1);
    assert_eq!(failures(&events), 1, "{events:?}");
    assert_eq!(
        stalls(&events, OUTPUT),
        [&Seen::Did(Action::Stalled {
            stream: OUTPUT,
            buffer: 64,
            silent: STALL,
        })]
    );
    // logged on the open, before any frame
    assert_eq!(reopens(&events, OUTPUT), [0], "{events:?}");
}

#[test]
fn the_first_callback_after_a_reopen_names_the_actual_buffer() {
    let mut h = Harness::new(Fake::default());
    let events = logged(&mut h, |h| {
        h.until(|h| h.fake().reopened == 1);
        h.stats.buffer_frames.store(96, Ordering::Relaxed);
        h.play();
        h.check();
        h.play();
        h.check();
    });
    let measured: Vec<_> = events
        .iter()
        .filter(|event| matches!(event, Seen::Did(Action::Measured { .. })))
        .collect();
    // the first open's, then the reopen's
    assert_eq!(measured.len(), 2, "{events:?}");
    assert_eq!(
        measured[1],
        &Seen::Did(Action::Measured { wanted: 0, got: 96 })
    );
}

#[test]
fn frames_that_keep_advancing_never_reopen() {
    let fake = Fake {
        input: true,
        ..Fake::default()
    };
    let mut h = Harness::new(fake);
    let events = logged(&mut h, |h| {
        for _ in 0..100 {
            h.play();
            h.hear();
            h.clock.advance(STALL / 2);
            h.check();
        }
    });
    assert!(h.fake().opens.is_empty());
    assert_eq!(h.stats.snapshot().stalls, 0);
    assert_eq!(failures(&events), 0, "{events:?}");
}

#[test]
fn an_input_that_stalls_is_reopened_alone() {
    let fake = Fake {
        input: true,
        ..Fake::default()
    };
    let mut h = Harness::new(fake);
    let events = logged(&mut h, |h| {
        while h.opened(INPUT) == 0 {
            h.play();
            h.clock.advance(STALL / 4);
            h.check();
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
    let events = logged(&mut h, |h| {
        h.clock.advance(STALL);
        h.check();
        assert_eq!(h.fake().reopened, 1);
        // frames start 100 ms after the open returned, then keep coming
        h.clock.advance(Duration::from_millis(100));
        h.check();
        for _ in 0..100 {
            h.play();
            h.clock.advance(STALL / 2);
            h.check();
        }
    });
    assert_eq!(h.fake().opens.len(), 1);
    assert_eq!(h.stats.snapshot().stalls, 1);
    assert_eq!(failures(&events), 1, "{events:?}");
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
    h.check();
    assert!(h.fake().opens.is_empty());
    h.clock.advance(Duration::from_millis(1));
    h.check();
    assert_eq!(h.fake().opens.len(), 1);
}

#[test]
fn lenient_stalls_at_the_greater_threshold() {
    let mut h = Harness::new(Fake::default());
    h.stats.buffer_frames.store(4800, Ordering::Relaxed);
    h.clock.advance(Duration::from_millis(799));
    h.check();
    assert!(h.fake().opens.is_empty());
    h.clock.advance(Duration::from_millis(1));
    h.check();
    assert_eq!(h.fake().opens.len(), 1);
}

#[test]
fn a_stall_after_a_reopen_names_the_size_it_opened_at() {
    let fake = Fake {
        buffer: Some(32),
        ..Fake::default()
    };
    let mut h = Harness::new(fake);
    let events = logged(&mut h, |h| h.until(|h| h.fake().opens.len() == 2));
    let buffers: Vec<u32> = stalls(&events, OUTPUT)
        .iter()
        .filter_map(|event| match event {
            Seen::Did(Action::Stalled { buffer, .. }) => Some(*buffer),
            _ => None,
        })
        .collect();
    // the first callback's size, then, with no callback since the reopen,
    // the size it opened at rather than 0
    assert_eq!(buffers, [32, 32]);
}
