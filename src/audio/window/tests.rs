use std::time::{Duration, Instant};

use super::*;
use crate::audio::Realtime;

fn snap(overruns: u64, load: f32) -> Snapshot {
    Snapshot {
        overruns,
        frames: overruns * 100,
        load,
        demotions: overruns,
        realtime: Realtime::Promoted,
        ..Default::default()
    }
}

#[test]
fn a_window_counts_only_its_own_span_and_its_worst_gauge() {
    let start = Instant::now();
    let mut window = Window::new(start);
    window.saw(&snap(2, 0.4));
    window.saw(&snap(3, 0.2));
    let (length, first) = window.close(start + Duration::from_millis(1000));
    assert_eq!(length, Duration::from_millis(1000));
    assert_eq!((first.overruns, first.frames, first.load), (3, 300, 0.4));
    window.saw(&snap(5, 0.1));
    let (_, second) = window.close(start + Duration::from_millis(2000));
    assert_eq!((second.overruns, second.frames, second.load), (2, 200, 0.1));
}

#[test]
fn a_window_keeps_the_run_total_of_demotions_and_the_state_now() {
    let start = Instant::now();
    let mut window = Window::new(start);
    window.saw(&snap(2, 0.0));
    window.close(start + Duration::from_millis(10));
    window.saw(&Snapshot {
        realtime: Realtime::Demoted,
        ..snap(4, 0.0)
    });
    let (_, second) = window.close(start + Duration::from_millis(20));
    assert_eq!((second.demotions, second.realtime), (4, Realtime::Demoted));
}

#[test]
fn a_window_is_due_once_its_length_has_passed() {
    let start = Instant::now();
    let window = Window::new(start);
    let every = Duration::from_millis(100);
    assert!(!window.due(start + Duration::from_millis(99), every));
    assert!(window.due(start + every, every));
    assert_eq!(window.ends(every), start + every);
}
