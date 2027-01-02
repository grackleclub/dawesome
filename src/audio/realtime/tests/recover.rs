use std::time::Instant;

use super::*;

const WAIT: Duration = Duration::from_secs(5);

struct Run {
    stream: StreamName,
    promoter: Promoter,
    stats: Arc<Stats>,
    promoted: mpsc::Receiver<Target>,
    _signals: MutexGuard<'static, ()>,
}

fn run(recover: Duration, demotions_max: u32) -> Run {
    run_on(StreamName::OutputAudio, recover, demotions_max)
}

fn run_on(stream: StreamName, recover: Duration, demotions_max: u32) -> Run {
    let signals = signals();
    let stats = Arc::new(Stats::default());
    let (tx, promoted) = mpsc::channel();
    let request = Request {
        recover,
        demotions_max,
        ..request()
    };
    let promoter = Promoter::with(
        request,
        Arc::clone(&stats),
        stream,
        move |target, request| {
            tx.send(target).unwrap();
            Outcome::Promoted {
                via: Via::Rtkit,
                priority: request.priority,
            }
        },
        kept,
    )
    .unwrap();
    Run {
        stream,
        promoter,
        stats,
        promoted,
        _signals: signals,
    }
}

impl Run {
    /// The next promotion, once the helper has marked it promoted.
    fn next(&self) -> Target {
        let target = self.promoted.recv_timeout(WAIT).unwrap();
        while self.stats.promotion(self.stream).realtime() != Realtime::Promoted {
            std::thread::yield_now();
        }
        target
    }

    fn none_within(&self, wait: Duration) {
        assert_eq!(
            self.promoted.recv_timeout(wait),
            Err(mpsc::RecvTimeoutError::Timeout)
        );
    }

    /// Demote as a SIGXCPU would, returning when it began.
    fn runaway(&self) -> Instant {
        let began = Instant::now();
        self.promoter.runaway();
        began
    }
}

#[test]
fn a_demoted_thread_is_promoted_again_after_a_clean_stretch() {
    let recover = Duration::from_millis(50);
    let run = run(recover, 3);
    let asked = ask_from_a_new_thread(&run.promoter.ask()).unwrap();
    assert_eq!(run.next(), asked);
    let began = run.runaway();
    assert_eq!(run.next(), asked);
    assert!(began.elapsed() >= recover);
}

#[test]
fn no_promotion_comes_before_the_clean_stretch() {
    let recover = Duration::from_millis(300);
    let run = run(recover, 3);
    ask_from_a_new_thread(&run.promoter.ask()).unwrap();
    run.next();
    run.runaway();
    run.none_within(recover / 2);
}

#[test]
fn a_heavy_callback_restarts_the_clean_stretch() {
    let recover = Duration::from_millis(200);
    let run = run(recover, 3);
    ask_from_a_new_thread(&run.promoter.ask()).unwrap();
    run.next();
    run.runaway();
    std::thread::sleep(recover / 4);
    let heavy = Instant::now();
    run.stats.record_load(HEAVY_LOAD);
    run.next();
    assert!(heavy.elapsed() >= recover);
}

#[test]
fn the_clean_stretch_doubles_after_each_demotion() {
    let recover = Duration::from_millis(50);
    let run = run(recover, 3);
    ask_from_a_new_thread(&run.promoter.ask()).unwrap();
    run.next();
    run.runaway();
    run.next();
    let began = run.runaway();
    run.next();
    assert!(began.elapsed() >= recover * 2);
}

#[test]
fn a_new_thread_after_a_demotion_waits_the_clean_stretch() {
    let recover = Duration::from_millis(50);
    let run = run(recover, 3);
    let ask = run.promoter.ask();
    ask_from_a_new_thread(&ask).unwrap();
    run.next();
    run.runaway();
    let asked_at = Instant::now();
    let reopened = ask_from_a_new_thread(&ask).unwrap();
    assert_eq!(run.next(), reopened);
    assert!(asked_at.elapsed() >= recover);
}

#[test]
fn past_the_cap_no_thread_is_promoted_again() {
    let recover = Duration::from_millis(20);
    let run = run(recover, 2);
    let ask = run.promoter.ask();
    ask_from_a_new_thread(&ask).unwrap();
    run.next();
    run.runaway();
    run.next();
    run.runaway();
    run.none_within(recover * 5);
    ask_from_a_new_thread(&ask).unwrap();
    run.none_within(recover * 5);
    assert_eq!(run.stats.snapshot().demotions, 2);
}

#[test]
fn a_cap_of_zero_never_promotes_after_the_first_demotion() {
    let recover = Duration::from_millis(20);
    let run = run(recover, 0);
    ask_from_a_new_thread(&run.promoter.ask()).unwrap();
    run.next();
    run.runaway();
    run.none_within(recover * 5);
}

#[test]
fn the_demotion_count_survives_a_snapshot() {
    let run = run(Duration::from_millis(20), 3);
    ask_from_a_new_thread(&run.promoter.ask()).unwrap();
    run.next();
    run.runaway();
    assert_eq!(run.stats.snapshot().demotions, 1);
    assert_eq!(run.stats.snapshot().demotions, 1);
}

#[test]
fn input_audio_recovers_by_its_own_load() {
    let recover = Duration::from_millis(200);
    let run = run_on(StreamName::InputAudio, recover, 3);
    ask_from_a_new_thread(&run.promoter.ask()).unwrap();
    run.next();
    run.runaway();
    std::thread::sleep(recover / 4);
    let heavy = Instant::now();
    run.stats.record_input_load(HEAVY_LOAD);
    run.next();
    assert!(heavy.elapsed() >= recover);
    assert_eq!(run.stats.snapshot().input_demotions, 1);
}
