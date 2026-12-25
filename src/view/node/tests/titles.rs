//! A node's title cut to its cap, and the letter a monitor's name badges.

use super::title::{cut, MARK};
use super::*;

#[test]
fn a_title_within_its_cap_is_whole() {
    let name = "lowpass";
    for cap in [usize::MAX, name.len() + 1, name.len()] {
        assert_eq!(cut(name, cap), (name, ""), "{cap}");
    }
    assert_eq!(cut("", 0), ("", ""));
}

#[test]
fn a_title_past_its_cap_is_cut_to_one_fewer_and_a_mark() {
    let name = "lowpass";
    for cap in 1..name.len() {
        let (head, mark) = cut(name, cap);
        assert_eq!(head, &name[..cap - 1], "{cap}");
        assert_eq!(mark, MARK, "{cap}");
        // the mark takes the cell the cap leaves
        assert_eq!(head.chars().count() + mark.chars().count(), cap, "{cap}");
    }
    // no room for a letter: the mark alone
    assert_eq!(cut(name, 0), ("", MARK));
}

#[test]
fn a_cap_counts_chars_not_bytes() {
    let name = "höhe";
    assert_eq!(cut(name, 4), (name, ""));
    assert_eq!(cut(name, 3), ("hö", MARK));
    assert_eq!(cut(name, 2), ("h", MARK));
}

#[test]
fn a_title_lies_on_the_top_border_between_the_corners() {
    let area = Rect::new(3, 2, 12, 5);
    let title = title(area, "lowpass", 3);
    assert_eq!(title.at.y, area.y);
    assert_eq!(title.at.height, 1);
    assert_eq!(title.at.x, area.x + 1);
    assert_eq!(title.at.right(), area.right() - 1);
    assert_eq!((title.head, title.mark), cut("lowpass", 3));
    // corners alone leave it no cell
    for wide in 0..=2 {
        let area = Rect {
            width: wide,
            ..area
        };
        assert!(
            super::title::title(area, "lowpass", 3).at.is_empty(),
            "{wide}"
        );
    }
}

#[test]
fn a_name_badges_the_first_letter_its_key_types() {
    let at = |monitor: Monitor, key: Option<Key>| {
        let mut keys = [None; Monitor::COUNT];
        keys[monitor as usize] = key;
        keyed(monitor, &keys)
    };
    for monitor in EVERY {
        let (name, _) = word(monitor);
        let first = name.chars().next().unwrap();
        assert_eq!(at(monitor, Some(Key::Char(first))), Some(0), "{monitor:?}");
        let last = name.chars().last().unwrap();
        assert_eq!(at(monitor, Some(Key::Char(last))), name.find(last));
        assert_eq!(at(monitor, None), None, "{monitor:?}");
        assert_eq!(at(monitor, Some(Key::Esc)), None, "{monitor:?}");
        assert_eq!(at(monitor, Some(Key::Char('#'))), None, "{monitor:?}");
    }
    // a capital is its own letter
    assert_eq!(at(Monitor::PeakHistory, Some(Key::Char('P'))), Some(0));
    assert_eq!(at(Monitor::PeakHistory, Some(Key::Char('p'))), None);
    assert_eq!(at(Monitor::Peak, Some(Key::Char('P'))), None);
}

#[test]
fn a_monitors_key_is_read_from_its_own_slot() {
    let mut keys = [None; Monitor::COUNT];
    keys[Monitor::Tuner as usize] = Some(Key::Char('e'));
    assert_eq!(
        keyed(Monitor::Tuner, &keys),
        word(Monitor::Tuner).0.find('e')
    );
    // `peak` has an `e` too, and no key
    assert_eq!(keyed(Monitor::Peak, &keys), None);
}
