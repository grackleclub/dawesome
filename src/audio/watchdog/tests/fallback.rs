use super::*;

#[test]
fn a_stream_that_dies_after_each_reopen_waits_retry_and_steps_up() {
    let mut h = Harness::new(at48());
    let events = logged(&mut h, |h| h.until(|h| h.fake().opens.len() == 5));
    // never sooner than `retry_ms` apart, however fast each one died
    assert!(h.gaps().iter().all(|&gap| gap == RETRY), "{:?}", h.gaps());
    // two stalls at each size
    assert_eq!(h.fake().sizes, [96, 192]);
    let steps = steps(&events);
    assert_eq!(steps.len(), 2, "{events:?}");
    assert_eq!(
        steps[0],
        &Event::Did(Action::FallBack {
            attempt: 2,
            current: 48,
            next: 96,
        })
    );
}

#[test]
fn a_step_up_reopens_both_streams() {
    let fake = Fake {
        input: true,
        ..at48()
    };
    let mut h = Harness::new(fake);
    let events = logged(&mut h, |h| {
        // the input keeps hearing; only the output stalls
        while h.fake().sizes.is_empty() || h.opened(INPUT) == 0 {
            h.hear();
            let next = h.check();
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
        h.check();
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
    // the second step finds the device's most and asks for nothing more
    assert_eq!(h.fake().sizes, [64]);
    assert_eq!(h.fake().buffer, Some(64));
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
    let events = logged(&mut h, |h| {
        // the input keeps hearing; only the output stalls
        while h.opened(INPUT) < 2 || h.opened(OUTPUT) < 4 {
            h.hear();
            let next = h.check();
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
    let events = logged(&mut h, |h| {
        h.until(|h| h.fake().reopened == 1);
        h.stats.buffer_frames.store(actual, Ordering::Relaxed);
        h.play();
        h.check();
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
        [&Event::Did(Action::Ignored {
            wanted: 48,
            got: 480,
        })]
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
    h.check();
    h.until(|h| !h.fake().sizes.is_empty());
    assert_eq!(h.fake().sizes, [96]);
}
