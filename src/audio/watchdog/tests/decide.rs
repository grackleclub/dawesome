use super::*;

const MS: Duration = Duration::from_millis(1);

/// A watchdog past its first measure, whose streams last moved at `start`.
fn heard(fake: Fake, config: WatchdogConfig) -> (Harness, Instant) {
    let mut h = Harness::configured(fake, config, buffer());
    h.dog.unheard = false;
    let start = h.clock.now();
    (h, start)
}

/// A look at `now`, with no frame since the start.
fn look(h: &Harness, now: Instant, buffer: u32) -> Seen {
    let asked = h.fake().buffer;
    Seen {
        now,
        output: Counters {
            frames: 0,
            buffer,
            asked,
        },
        input: Counters {
            frames: 0,
            buffer,
            asked,
        },
    }
}

#[test]
fn the_first_callback_is_measured() {
    let h = Harness::new(Fake::default());
    let seen = look(&h, h.clock.now(), 96);
    assert_eq!(
        h.dog.decide(&seen),
        Step::Act(Action::Measured { wanted: 0, got: 96 })
    );
}

#[test]
fn a_stream_silent_for_the_threshold_stalls() {
    let (h, start) = heard(Fake::default(), config());
    assert_eq!(
        h.dog.decide(&look(&h, start + STALL, 64)),
        Step::Act(Action::Stalled {
            stream: OUTPUT,
            buffer: 64,
            silent: STALL,
        })
    );
}

#[test]
fn a_stream_silent_for_less_waits_until_the_threshold() {
    let (h, start) = heard(Fake::default(), config());
    assert_eq!(
        h.dog.decide(&look(&h, start + 199 * MS, 64)),
        Step::Wait(start + STALL)
    );
}

#[test]
fn frames_since_the_last_look_restart_the_wait() {
    let (mut h, start) = heard(Fake::default(), config());
    let mut seen = look(&h, start + 150 * MS, 64);
    seen.output.frames = 64;
    h.dog.observe(&seen);
    seen.now = start + STALL;
    assert_eq!(h.dog.decide(&seen), Step::Wait(start + 350 * MS));
}

#[test]
fn a_stall_with_no_callback_since_its_open_names_the_size_it_asked() {
    let fake = Fake {
        buffer: Some(32),
        ..Fake::default()
    };
    let (h, start) = heard(fake, config());
    assert_eq!(
        h.dog.decide(&look(&h, start + STALL, 0)),
        Step::Act(Action::Stalled {
            stream: OUTPUT,
            buffer: 32,
            silent: STALL,
        })
    );
}

#[test]
fn an_input_silent_for_the_threshold_stalls_alone() {
    let fake = Fake {
        input: true,
        ..Fake::default()
    };
    let (mut h, start) = heard(fake, config());
    h.dog.watches[0].moved = start + 150 * MS;
    assert_eq!(
        h.dog.decide(&look(&h, start + STALL, 64)),
        Step::Act(Action::Stalled {
            stream: INPUT,
            buffer: 64,
            silent: STALL,
        })
    );
}

#[test]
fn a_down_stream_reopens_once_due() {
    let (mut h, start) = heard(at48(), config());
    h.dog.failures = 1;
    h.dog.watches[0].state = State::Down {
        at: start + 300 * MS,
    };
    assert_eq!(
        h.dog.decide(&look(&h, start + 300 * MS, 48)),
        Step::Act(Action::Reopen { stream: OUTPUT })
    );
    assert_eq!(
        h.dog.decide(&look(&h, start + 299 * MS, 48)),
        Step::Wait(start + 300 * MS)
    );
}

#[test]
fn strict_stalls_at_the_lesser_threshold() {
    let config = WatchdogConfig {
        strict: true,
        ..config()
    };
    let (h, start) = heard(Fake::default(), config);
    // 8 × 4800 frames at 48 kHz: 800 ms, against 200 ms
    assert_eq!(
        h.dog.decide(&look(&h, start + 199 * MS, 4800)),
        Step::Wait(start + STALL)
    );
    assert!(matches!(
        h.dog.decide(&look(&h, start + STALL, 4800)),
        Step::Act(Action::Stalled { .. })
    ));
}

#[test]
fn lenient_stalls_at_the_greater_threshold() {
    let (h, start) = heard(Fake::default(), config());
    assert_eq!(
        h.dog.decide(&look(&h, start + 799 * MS, 4800)),
        Step::Wait(start + 800 * MS)
    );
    assert!(matches!(
        h.dog.decide(&look(&h, start + 800 * MS, 4800)),
        Step::Act(Action::Stalled { .. })
    ));
}

#[test]
fn a_second_stall_at_a_size_returns_a_fall_back() {
    let (mut h, _) = heard(at48(), config());
    h.dog.failures = 1;
    let acted = h.dog.act(Action::Stalled {
        stream: OUTPUT,
        buffer: 48,
        silent: STALL,
    });
    assert_eq!(
        acted,
        Acted {
            reopened: None,
            then: Some(Action::FallBack {
                attempt: 2,
                current: 48,
                next: 96,
            }),
        }
    );
}

#[test]
fn a_measure_that_differs_from_the_ask_is_ignored_once_at_the_second_stall() {
    let (mut h, _) = heard(at48(), config());
    h.dog.act(Action::Measured {
        wanted: 48,
        got: 480,
    });
    h.dog.failures = 1;
    let stall = Action::Stalled {
        stream: OUTPUT,
        buffer: 480,
        silent: STALL,
    };
    let ignored = Some(Action::Ignored {
        wanted: 48,
        got: 480,
    });
    assert_eq!(h.dog.act(stall.clone()).then, ignored);
    assert_eq!(h.dog.act(stall).then, None);
}
