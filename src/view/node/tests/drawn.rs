//! The characters a node draws, one snapshot per shape. Styles are in
//! `ink`.

use super::*;

/// `node` drawn in `area`, a line per row, trailing blanks dropped.
fn text(node: &Node, area: Rect) -> String {
    let (buffer, _) = draw(node, area);
    let rows = (area.y..area.bottom()).map(|y| {
        let row: String = (area.x..area.right())
            .map(|x| buffer[(x, y)].symbol())
            .collect();
        row.trim_end().to_string()
    });
    rows.collect::<Vec<_>>().join("\n")
}

#[test]
fn a_small_node_listing_its_body() {
    let dim = Row {
        dim: true,
        ..Row::pair("last", "c4")
    };
    let body = [Row::pair("oct", "+0"), Row::line("1 in"), dim];
    let node = Node {
        title: "qwerty",
        body: &body,
        overflow: "+2 more",
        ..node()
    };
    let area = Rect {
        width: 16,
        ..asked(node.title, &body, &[])
    };
    insta::assert_snapshot!(text(&node, area));
}

#[test]
fn a_small_node_with_monitors_and_a_tray() {
    let shown = [Monitor::Peak, Monitor::Oscilloscope, Monitor::Spectrum];
    let words = words(true, true);
    let node = Node {
        monitors: &shown,
        hidden: &[Monitor::PeakHistory, Monitor::Tuner],
        words: Some(&words),
        ..node()
    };
    insta::assert_snapshot!(text(&node, asked(TITLE, &[], &shown)));
}

#[test]
fn a_tapped_node_at_its_least_width_hiding_every_monitor() {
    let words = words(true, true);
    let node = Node {
        title: "o",
        hidden: &EVERY,
        words: Some(&words),
        ..node()
    };
    insta::assert_snapshot!(text(&node, Rect::new(3, 2, TRAY as u16, 3)));
}

#[test]
fn a_small_node_stacking_every_monitor() {
    let words = words(false, true);
    let node = Node {
        monitors: &EVERY,
        words: Some(&words),
        ..node()
    };
    insta::assert_snapshot!(text(&node, asked(TITLE, &[], &EVERY)));
}

#[test]
fn a_large_node_with_every_monitor() {
    let words = words(true, true);
    let node = Node {
        monitors: &EVERY,
        large: true,
        words: Some(&words),
        ..node()
    };
    insta::assert_snapshot!(text(&node, Rect::new(3, 2, 64, 21)));
}

#[test]
fn a_node_cut_on_the_right_and_bottom() {
    let words = words(true, true);
    let node = Node {
        title: "a voice named long",
        cap: 12,
        monitors: &EVERY,
        cut: Cut {
            right: true,
            bottom: true,
        },
        words: Some(&words),
        overflow: "+1 more",
        ..node()
    };
    let whole = asked(TITLE, &[], &EVERY);
    let area = Rect {
        width: whole.width - 9,
        height: whole.height - 6,
        ..whole
    };
    insta::assert_snapshot!(text(&node, area));
}

#[test]
fn draw_says_what_was_laid_in_the_part_of_its_area_the_buffer_has() {
    let words = words(true, true);
    let shown = [Monitor::Peak, Monitor::Tuner];
    let node = Node {
        monitors: &shown,
        hidden: &[Monitor::Spectrum],
        words: Some(&words),
        ..node()
    };
    let area = asked(TITLE, &[], &shown);
    let (_, placed) = draw(&node, area);
    assert_eq!(placed, node.laid(area).placed());
    assert!(!placed.right.is_empty());

    let seen = Rect::new(0, 0, area.right() - 4, area.bottom() - 1);
    let mut buffer = Buffer::empty(seen);
    let placed = node.draw(area, &mut buffer);
    assert_eq!(placed, node.laid(area.intersection(seen)).placed());

    let mut buffer = Buffer::empty(seen);
    let off = Rect::new(seen.right(), seen.bottom(), 9, 9);
    assert_eq!(node.draw(off, &mut buffer), Placed::default());
    assert_eq!(buffer, Buffer::empty(seen));
}

#[test]
fn any_size_draws_without_panic() {
    let body = [Row::pair("oct", "+0")];
    let words = words(true, true);
    for width in 0..40 {
        for height in 0..12 {
            for cut in [false, true] {
                let node = Node {
                    title: "a long title",
                    body: &body,
                    monitors: &EVERY,
                    hidden: &EVERY,
                    large: height > 6,
                    cut: Cut {
                        right: cut,
                        bottom: cut,
                    },
                    words: Some(&words),
                    overflow: "+3 more",
                    ..node()
                };
                // off the corner, so a write before the area panics too
                draw(&node, Rect::new(3, 2, width, height));
            }
        }
    }
}
