use super::*;

#[test]
fn a_view_reads_what_was_set() {
    let published = Published::new(3);
    published.set(1, [true, false, true, false]);
    published.set(2, [false, true, false, true]);
    let mut shown = Vec::new();
    published.read(&mut shown);
    assert_eq!(
        shown,
        [
            [false; 4],
            [true, false, true, false],
            [false, true, false, true],
        ]
    );
}

#[test]
fn muted_and_shown_keep_each_other() {
    let published = Published::new(2);
    published.set(1, [true, false, false, true]);
    published.set_muted(1, true);
    published.set(1, [false, true, false, false]);
    let (mut shown, mut muted) = (Vec::new(), Vec::new());
    published.read(&mut shown);
    published.read_muted(&mut muted);
    assert_eq!(shown[1], [false, true, false, false]);
    assert_eq!(muted, [false, true]);
    assert!(published.muted(1));
    assert!(!published.muted(2));
    published.set_muted(1, false);
    published.read(&mut shown);
    published.read_muted(&mut muted);
    assert_eq!(shown[1], [false, true, false, false]);
    assert_eq!(muted, [false, false]);
}
