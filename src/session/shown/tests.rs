use super::*;

#[test]
fn a_view_reads_what_was_set() {
    let store = Shown::new(3);
    store.set(1, [true, false, true, false]);
    store.set(2, [false, true, false, true]);
    let mut shown = Vec::new();
    store.read(&mut shown);
    assert_eq!(
        shown,
        [
            [false; 4],
            [true, false, true, false],
            [false, true, false, true],
        ]
    );
}
