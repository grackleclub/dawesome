use super::*;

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
    let events = logged(&mut h, |h| h.until(|h| h.fake().reopened == 1));
    assert_eq!(h.fake().opens.len(), 10_001);
    assert!(h.gaps().iter().all(|&gap| gap == RETRY));
    assert_eq!(h.stats.snapshot().stalls, 1);
    // the stall and each refusal
    assert_eq!(failures(&events), 10_001);
    let attempts = events
        .iter()
        .filter(|event| matches!(event, Seen::Did(Action::Reopen { .. })))
        .count();
    assert_eq!(attempts, 10_001);
    let refused = events
        .iter()
        .find(|event| matches!(event, Seen::Got(Reopened::Failed { .. })));
    assert!(
        matches!(
            refused,
            Some(Seen::Got(Reopened::Failed {
                stream: OUTPUT,
                retry: RETRY,
                ..
            }))
        ),
        "{refused:?}"
    );
}

#[test]
fn waiting_for_the_parts_is_not_an_error() {
    let fake = Fake { held: 3, ..at48() };
    let mut h = Harness::new(fake);
    let events = logged(&mut h, |h| h.until(|h| h.fake().reopened == 1));
    // a callback at the asked size between looks
    let buffer = Duration::from_millis(1);
    assert_eq!(h.gaps(), [buffer, buffer, buffer]);
    assert_eq!(failures(&events), 1, "{events:?}");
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
        h.check();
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
fn a_reopen_is_heard_before_it_opens_and_its_result_after() {
    let journal = Arc::new(Mutex::new(Vec::new()));
    let fake = Fake {
        journal: Arc::clone(&journal),
        ..Fake::default()
    };
    let mut h = Harness::new(fake);
    while h.fake().reopened == 0 {
        let heard = Arc::clone(&journal);
        let result = Arc::clone(&journal);
        let next = step(
            &mut h.dog,
            move |action| {
                if matches!(action, Action::Reopen { .. }) {
                    heard.lock().unwrap().push("reopen");
                }
            },
            move |_| result.lock().unwrap().push("reopened"),
        );
        if let Some(at) = next {
            h.clock.set(at);
        }
    }
    assert_eq!(*journal.lock().unwrap(), ["reopen", "open", "reopened"]);
}
