use super::*;
use std::sync::mpsc;
use std::time::Duration;

fn request() -> Request {
    Request {
        priority: 19,
        cpu_limit: Duration::from_millis(200),
    }
}

#[test]
fn a_request_is_held_to_the_limits() {
    let limits = Limits {
        priority: 10,
        cpu_limit: Duration::from_millis(50),
    };
    assert_eq!(request().within(&limits), limits.into_request());
}

#[test]
fn a_request_under_the_limits_is_unchanged() {
    let limits = Limits {
        priority: 99,
        cpu_limit: Duration::from_secs(1),
    };
    assert_eq!(request().within(&limits), request());
}

fn promoter() -> (Promoter, mpsc::Receiver<Target>) {
    let (tx, rx) = mpsc::channel();
    let promoter = Promoter::with(request(), Arc::default(), move |target, _| {
        tx.send(target).unwrap();
        Outcome::Unsupported
    })
    .unwrap();
    (promoter, rx)
}

#[cfg(target_os = "linux")]
#[test]
fn a_refused_request_is_recorded() {
    let stats = Arc::new(Stats::default());
    let (tx, rx) = mpsc::channel();
    let promoter = Promoter::with(request(), Arc::clone(&stats), move |_, _| {
        let refused = Outcome::Refused {
            direct: String::new(),
            rtkit: String::new(),
        };
        // the helper records after this returns, so the test waits below
        tx.send(()).unwrap();
        refused
    })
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
