//! A body row: how wide it is, and where its value goes.

use super::row::GAP;
use super::*;

#[test]
fn a_row_is_as_wide_as_its_key_a_gap_and_its_value() {
    let row = Row::pair("cutoff", "1.2 kHz");
    assert_eq!(row.width(), row.key.len() + GAP + row.value.len());
    // one alone takes no gap
    assert_eq!(Row::line("1 in").width(), "1 in".len());
    assert_eq!(Row::pair("", "+0").width(), "+0".len());
    assert_eq!(Row::default().width(), 0);
    let styled = Row::styled(Line::from(vec![Span::raw("c"), Span::raw("4")]));
    assert_eq!(styled.width(), 2);
}

#[test]
fn a_value_ends_at_the_right_edge() {
    let row = Row::pair("res", "0.50");
    let count = row.value.len();
    let value = row.value(row.width());
    assert_eq!((value.at, value.skip), (row.key.len() + GAP, 0));
    for spare in [1, 14] {
        let width = row.width() + spare;
        let value = row.value(width);
        assert_eq!(value.at + count, width, "{spare}");
        assert_eq!(value.skip, 0, "{spare}");
        assert!(value.room >= count, "{spare}");
    }
}

#[test]
fn a_row_too_narrow_cuts_its_value_from_the_left_never_its_key() {
    let row = Row::pair("gate", "release");
    let (key, count) = (row.key.len(), row.value.len());
    // the gap closes to a space before a letter is cut
    let value = row.value(row.width() - 1);
    assert_eq!((value.at, value.skip), (key + 1, 0));
    for width in key + 1..row.width() - 1 {
        let value = row.value(width);
        assert_eq!(value.at, key + 1, "{width}");
        assert_eq!(value.at + count - value.skip, width, "{width}");
        assert_eq!(value.room, count - value.skip, "{width}");
    }
    // the key and its space, or less: no value at all
    for width in 0..=key + 1 {
        let value = row.value(width);
        assert_eq!((value.skip, value.room), (count, 0), "{width}");
        assert_eq!(value.at, width, "{width}");
    }
}

#[test]
fn a_value_without_a_key_has_the_whole_row() {
    let row = Row::pair("", "release");
    let count = row.value.len();
    let value = row.value(count + 3);
    assert_eq!((value.at, value.skip, value.room), (3, 0, count + 3));
    let value = row.value(count - 2);
    assert_eq!((value.at, value.skip, value.room), (0, 2, count - 2));
}
