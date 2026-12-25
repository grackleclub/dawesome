use super::*;
use crate::graph::Monitor;

#[test]
fn a_view_reads_what_was_set() {
    let store = Shown::new(3);
    store.set(1, [true, false, true, false, false]);
    store.set(2, [false, true, false, false, true]);
    let mut shown = Vec::new();
    store.read(&mut shown);
    assert_eq!(
        shown,
        [
            [false; Monitor::COUNT],
            [true, false, true, false, false],
            [false, true, false, false, true],
        ]
    );
}

#[test]
fn muted_and_shown_keep_each_other() {
    let store = Shown::new(2);
    store.set(1, [true, false, false, false, true]);
    store.set_muted(1, true);
    store.set(1, [false, true, false, false, false]);
    let (mut shown, mut muted) = (Vec::new(), Vec::new());
    store.read(&mut shown);
    store.read_muted(&mut muted);
    assert_eq!(shown[1], [false, true, false, false, false]);
    assert_eq!(muted, [false, true]);
    assert!(store.muted(1));
    assert!(!store.muted(2));
    store.set_muted(1, false);
    store.read(&mut shown);
    store.read_muted(&mut muted);
    assert_eq!(shown[1], [false, true, false, false, false]);
    assert_eq!(muted, [false, false]);
}
