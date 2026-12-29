//! A node laid out whole: its frame, what goes inside it, and what `draw`
//! says it placed.

use super::*;

const AREA: Rect = Rect::new(3, 2, 40, 16);
const RIGHT_CUT: Cut = Cut {
    right: true,
    bottom: false,
};
const BOTTOM_CUT: Cut = Cut {
    right: false,
    bottom: true,
};

#[test]
fn an_uncut_node_has_every_border_and_no_mark() {
    let node = node();
    let laid = node.laid(AREA);
    assert_eq!(laid.borders, Borders::ALL);
    assert_eq!(laid.mark, None);
}

#[test]
fn a_cut_opens_that_side_and_one_on_the_right_is_marked_in_the_corner() {
    let cut = |cut: Cut, area: Rect| {
        let node = Node { cut, ..node() };
        let laid = node.laid(area);
        (laid.borders, laid.mark)
    };
    let corner = (AREA.right() - 1, AREA.y);
    let open = Borders::ALL - Borders::RIGHT;
    assert_eq!(cut(RIGHT_CUT, AREA), (open, Some(corner)));
    assert_eq!(
        cut(BOTTOM_CUT, AREA),
        (Borders::ALL - Borders::BOTTOM, None)
    );
    // the mark never takes the left corner
    assert_eq!(cut(RIGHT_CUT, Rect { width: 1, ..AREA }), (open, None));
}

#[test]
fn the_inside_runs_on_to_a_cut_edge() {
    let inner = |cut: Cut| {
        let node = Node { cut, ..node() };
        let Body::Small(small) = node.laid(AREA).body else {
            panic!("a small node");
        };
        small.rows
    };
    let whole = inner(Cut::default());
    assert_eq!(whole, small(inside(AREA), &[]).rows);
    let right = inner(RIGHT_CUT);
    assert_eq!(
        (right.right(), right.bottom()),
        (whole.right() + 1, whole.bottom())
    );
    let bottom = inner(BOTTOM_CUT);
    assert_eq!(
        (bottom.right(), bottom.bottom()),
        (whole.right(), whole.bottom() + 1)
    );
}

#[test]
fn a_node_cut_at_the_bottom_has_no_words_tray_or_note() {
    let words = words(true, true);
    let border = |cut: Cut| {
        let node = Node {
            hidden: &EVERY,
            words: Some(&words),
            overflow: "+1 more",
            cut,
            ..node()
        };
        node.laid(AREA).border
    };
    assert_eq!(border(BOTTOM_CUT), Border::default());
    for cut in [Cut::default(), RIGHT_CUT] {
        let border = border(cut);
        assert!(!border.note.is_empty() && !border.keys.is_empty());
        assert!(!border.left.is_empty() && !border.right.is_empty());
    }
}

#[test]
fn the_border_takes_the_nodes_words_hidden_keys_and_overflow() {
    let words = words(true, true);
    let mut keys = KEYS;
    keys[Monitor::Spectrum as usize] = None;
    let hidden = [Monitor::Tuner, Monitor::Spectrum, Monitor::Peak];
    // chars, not bytes
    let overflow = "+1 möre";
    let node = Node {
        hidden: &hidden,
        keys: &keys,
        words: Some(&words),
        overflow,
        ..node()
    };
    let tray = tray(&hidden, &keys);
    let chars = overflow.chars().count();
    let expected = border(AREA, Some(words.sizes()), &tray, chars);
    assert_eq!(node.laid(AREA).border, expected);
    assert_eq!(expected.keys.len(), 2);

    let wordless = Node {
        words: None,
        ..node
    };
    assert_eq!(wordless.laid(AREA).border, border(AREA, None, &tray, chars));
}

#[test]
fn the_title_is_cut_to_the_nodes_cap() {
    let node = Node { cap: 3, ..node() };
    assert_eq!(node.laid(AREA).title, title(AREA, TITLE, 3));
}

#[test]
fn small_stacks_its_monitors_and_large_boxes_them() {
    let shown = [Monitor::Oscilloscope, Monitor::Spectrum];
    let node = Node {
        monitors: &shown,
        spectrum: 30,
        ..node()
    };
    let inner = inside(AREA);
    assert_eq!(node.laid(AREA).body, Body::Small(small(inner, &shown)));
    let node = Node {
        large: true,
        ..node
    };
    assert_eq!(node.laid(AREA).body, Body::Large(large(inner, &shown, 30)));
    assert_ne!(large(inner, &shown, 30), large(inner, &shown, 50));
}

#[test]
fn placed_names_each_shown_monitors_title_and_no_other() {
    let shown = [Monitor::Tuner, Monitor::Peak, Monitor::Spectrum];
    for is_large in [false, true] {
        let node = Node {
            monitors: &shown,
            large: is_large,
            ..node()
        };
        let laid = node.laid(AREA);
        let titles: Vec<(Monitor, Rect)> = match &laid.body {
            Body::Small(small) => {
                let slots = small.peak.iter().chain(&small.stack);
                slots.map(|slot| (slot.monitor, slot.title)).collect()
            }
            Body::Large(boxes) => boxes.iter().map(|b| (b.monitor, b.title)).collect(),
        };
        assert_eq!(titles.len(), shown.len());
        let placed = laid.placed();
        for (monitor, title) in titles {
            assert!(!title.is_empty(), "{monitor:?}");
            assert_eq!(placed.titles[monitor as usize], title, "{monitor:?}");
        }
        for monitor in EVERY.iter().filter(|m| !shown.contains(m)) {
            assert_eq!(placed.titles[*monitor as usize], Rect::default());
        }
        assert_eq!(
            (placed.left, placed.right),
            (Rect::default(), Rect::default())
        );
    }
}

#[test]
fn each_tray_key_is_placed_where_its_monitors_title_would_be() {
    let words = words(true, true);
    // not the order titles index by
    let hidden = [Monitor::Tuner, Monitor::Oscilloscope];
    let shown = [Monitor::Peak];
    let node = Node {
        monitors: &shown,
        hidden: &hidden,
        words: Some(&words),
        ..node()
    };
    let laid = node.laid(AREA);
    let placed = laid.placed();
    assert_eq!(laid.border.keys.len(), hidden.len());
    for (slot, monitor) in laid.border.keys.iter().zip(hidden) {
        assert_eq!(slot.monitor, monitor);
        assert_eq!(placed.titles[monitor as usize], slot.at, "{monitor:?}");
    }
    let Body::Small(small) = &laid.body else {
        panic!("a small node");
    };
    let peak = small.peak.unwrap().title;
    assert_eq!(placed.titles[Monitor::Peak as usize], peak);
    for monitor in [Monitor::Spectrum, Monitor::PeakHistory] {
        assert_eq!(placed.titles[monitor as usize], Rect::default());
    }
    assert_eq!(
        (placed.left, placed.right),
        (laid.border.left, laid.border.right)
    );
    assert!(!placed.left.is_empty() && !placed.right.is_empty());
    assert_eq!(placed.mute, Rect::default());
}
