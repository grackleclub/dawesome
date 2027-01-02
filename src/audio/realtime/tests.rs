use super::*;
use crate::spec::StreamName;
use std::sync::{mpsc, MutexGuard};
use std::time::Duration;

#[cfg(target_os = "linux")]
mod recover;

fn request() -> Request {
    Request {
        priority: 19,
        cpu_limit: Duration::from_millis(200),
        recover: Duration::from_millis(50),
        demotions_max: 3,
    }
}

static SIGNALS: Mutex<()> = Mutex::new(());

// SIGXCPU reaches every watcher in the process, so a test that raises it
// and a test that counts demotions cannot overlap
fn signals() -> MutexGuard<'static, ()> {
    SIGNALS.lock().unwrap_or_else(PoisonError::into_inner)
}

#[test]
fn a_request_is_held_to_the_limits() {
    let limits = Limits {
        priority: 10,
        cpu_limit: Duration::from_millis(50),
    };
    let held = Request {
        priority: limits.priority,
        cpu_limit: limits.cpu_limit,
        ..request()
    };
    assert_eq!(request().within(&limits), held);
}

#[test]
fn a_request_under_the_limits_is_unchanged() {
    let limits = Limits {
        priority: 99,
        cpu_limit: Duration::from_secs(1),
    };
    assert_eq!(request().within(&limits), request());
}

fn kept(_: Target) -> Result<(), String> {
    Ok(())
}

fn promoter() -> (Promoter, mpsc::Receiver<Target>) {
    let (tx, rx) = mpsc::channel();
    let promoter = Promoter::with(
        request(),
        Arc::default(),
        StreamName::OutputAudio,
        move |target, _| {
            tx.send(target).unwrap();
            Outcome::Unsupported
        },
        kept,
    )
    .unwrap();
    (promoter, rx)
}

#[cfg(target_os = "linux")]
#[test]
fn a_refused_request_is_recorded() {
    let stats = Arc::new(Stats::default());
    let (tx, rx) = mpsc::channel();
    let promoter = Promoter::with(
        request(),
        Arc::clone(&stats),
        StreamName::OutputAudio,
        move |_, _| {
            let refused = Outcome::Refused {
                direct: String::new(),
                rtkit: String::new(),
            };
            // the helper records after this returns, so the test waits below
            tx.send(()).unwrap();
            refused
        },
        kept,
    )
    .unwrap();
    ask_from_a_new_thread(&promoter.ask());
    rx.recv_timeout(Duration::from_secs(5)).unwrap();
    // dropping joins the helper, which has recorded by then
    drop(promoter);
    assert_eq!(stats.snapshot().realtime, Realtime::Refused);
}

fn ask_from_a_new_thread(ask: &Ask) -> Option<Target> {
    let ask = ask.clone();
    std::thread::spawn(move || {
        ask.current_thread();
        os::current()
    })
    .join()
    .unwrap()
}

#[cfg(target_os = "linux")]
#[test]
fn the_helper_promotes_the_thread_that_asked() {
    let (promoter, rx) = promoter();
    let asked = ask_from_a_new_thread(&promoter.ask()).unwrap();
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(asked));
}

// a watchdog reopen runs the callback on a new thread
#[cfg(target_os = "linux")]
#[test]
fn each_new_thread_is_promoted_in_turn() {
    let (promoter, rx) = promoter();
    let ask = promoter.ask();
    let first = ask_from_a_new_thread(&ask).unwrap();
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(first));
    let second = ask_from_a_new_thread(&ask).unwrap();
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(second));
    assert_ne!(first, second);
}

#[test]
fn asking_never_allocates() {
    let (promoter, _rx) = promoter();
    let ask = promoter.ask();
    let info = allocation_counter::measure(|| ask.current_thread());
    assert_eq!(info.count_total, 0);
}

// a callback past its soft CPU limit gets SIGXCPU; the hard limit kills
#[cfg(target_os = "linux")]
#[test]
fn a_cpu_limit_signal_demotes_the_promoted_thread() {
    let _signals = signals();
    let stats = Arc::new(Stats::default());
    let (promoted_tx, promoted) = mpsc::channel();
    let (demoted_tx, demoted) = mpsc::channel();
    let promoter = Promoter::with(
        request(),
        Arc::clone(&stats),
        StreamName::OutputAudio,
        move |_, request| {
            promoted_tx.send(()).unwrap();
            Outcome::Promoted {
                via: Via::Rtkit,
                priority: request.priority,
            }
        },
        move |target| {
            demoted_tx.send(target).unwrap();
            Ok(())
        },
    )
    .unwrap();
    let asked = ask_from_a_new_thread(&promoter.ask()).unwrap();
    promoted.recv_timeout(Duration::from_secs(5)).unwrap();
    // the helper marks the thread promoted once promote returns
    while stats.snapshot().realtime != Realtime::Promoted {
        std::thread::yield_now();
    }
    signal_hook::low_level::raise(signal_hook::consts::SIGXCPU).unwrap();
    assert_eq!(demoted.recv_timeout(Duration::from_secs(5)), Ok(asked));
    drop(promoter);
    assert_eq!(stats.snapshot().demotions, 1);
}

#[cfg(target_os = "linux")]
#[test]
fn the_cpu_limit_never_rises_above_the_existing_hard_limit() {
    let asked = Duration::from_millis(200);
    assert_eq!(
        os::cpu_limits(asked, Some(Duration::from_millis(50))),
        (Duration::from_millis(25), Duration::from_millis(50))
    );
    assert_eq!(
        os::cpu_limits(asked, None),
        (Duration::from_millis(100), asked)
    );
}

fn promoted_on(stats: &Arc<Stats>, stream: StreamName) -> (Promoter, mpsc::Receiver<Target>) {
    let (tx, rx) = mpsc::channel();
    let promoter = Promoter::with(
        request(),
        Arc::clone(stats),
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
    ask_from_a_new_thread(&promoter.ask()).unwrap();
    rx.recv_timeout(Duration::from_secs(5)).unwrap();
    while stats.promotion(stream).realtime() != Realtime::Promoted {
        std::thread::yield_now();
    }
    (promoter, rx)
}

// SIGXCPU does not say which thread overran
#[cfg(target_os = "linux")]
#[test]
fn a_cpu_limit_signal_demotes_both_streams() {
    let _signals = signals();
    let stats = Arc::new(Stats::default());
    let (output, _) = promoted_on(&stats, StreamName::OutputAudio);
    let (input, _) = promoted_on(&stats, StreamName::InputAudio);
    signal_hook::low_level::raise(signal_hook::consts::SIGXCPU).unwrap();
    for stream in [StreamName::OutputAudio, StreamName::InputAudio] {
        while stats.promotion(stream).demotions() == 0 {
            std::thread::yield_now();
        }
    }
    drop((output, input));
    let snap = stats.snapshot();
    assert_eq!((snap.demotions, snap.input_demotions), (1, 1));
}
