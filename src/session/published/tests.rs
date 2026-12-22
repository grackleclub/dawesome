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
