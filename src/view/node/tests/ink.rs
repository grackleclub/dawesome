//! What a style means, read at a cell the node's decisions name.

use ratatui::buffer::Cell;
use ratatui::style::Modifier;

use super::*;

const LABEL: Style = Style::new().fg(Color::Yellow);

/// The cells of `at`, left to right.
fn cells(buffer: &Buffer, at: Rect) -> Vec<&Cell> {
    (at.x..at.right()).map(|x| &buffer[(x, at.y)]).collect()
}

/// How far into `at` each cell in the badge's color is.
fn badged(buffer: &Buffer, at: Rect) -> Vec<usize> {
    let cells = cells(buffer, at).into_iter().enumerate();
    cells
        .filter(|(_, cell)| cell.fg == BADGE.fg.unwrap())
        .map(|(i, _)| i)
        .collect()
}

#[test]
fn a_small_name_badges_the_letter_of_its_key_alone() {
    let node = Node {
        monitors: &EVERY,
        ..node()
    };
    let area = asked(TITLE, &[], &EVERY);
    let (buffer, placed) = draw(&node, area);
    for monitor in EVERY {
        let at = placed.titles[monitor as usize];
        let key = keyed(monitor, &KEYS).unwrap();
        assert_eq!(badged(&buffer, at), [key], "{monitor:?}");
    }
}

#[test]
fn a_large_title_badges_the_letter_of_its_key_alone() {
    let node = Node {
        monitors: &EVERY,
        large: true,
        ..node()
    };
    let (buffer, placed) = draw(&node, Rect::new(3, 2, 64, 21));
    for monitor in EVERY {
        let at = placed.titles[monitor as usize];
        // past the title's leading space
        let key = keyed(monitor, &KEYS).unwrap() + 1;
        assert_eq!(badged(&buffer, at), [key], "{monitor:?}");
    }
}

#[test]
fn a_name_whose_monitor_has_no_key_has_no_badge() {
    let mut keys = KEYS;
    keys[Monitor::Spectrum as usize] = None;
    let node = Node {
        monitors: &EVERY,
        keys: &keys,
        ..node()
    };
    let (buffer, placed) = draw(&node, asked(TITLE, &[], &EVERY));
    let at = placed.titles[Monitor::Spectrum as usize];
    assert!(!at.is_empty());
    assert!(badged(&buffer, at).is_empty());
}

#[test]
fn a_tray_badges_its_keys_and_its_spaces_keep_their_own_ink() {
    let words = words(false, true);
    let node = Node {
        focus: FOCUS,
        hidden: &EVERY,
        words: Some(&words),
        ..node()
    };
    let area = Rect::new(3, 2, TRAY as u16 + 7, 3);
    let laid = node.laid(area);
    let (buffer, _) = draw(&node, area);
    let border = &laid.border;
    assert!(border.tray.width > border.keys.len() as u16);
    for x in border.tray.x..border.tray.right() {
        let cell = &buffer[(x, border.tray.y)];
        match border.keys.iter().find(|slot| slot.at.x == x) {
            Some(slot) => {
                assert_eq!(cell.symbol(), slot.key.to_string(), "{x}");
                assert_eq!(cell.fg, BADGE.fg.unwrap(), "{x}");
            }
            None => {
                assert_eq!(cell.symbol(), " ", "{x}");
                assert_eq!(cell.fg, Color::Reset, "{x}");
            }
        }
    }
    // the border either side keeps the focus color
    assert_eq!(
        buffer[(border.tray.x - 1, border.tray.y)].fg,
        FOCUS.fg.unwrap()
    );
}

#[test]
fn a_word_keeps_its_own_ink_on_a_colored_border() {
    let word = Line::from(vec![
        Span::raw(" "),
        Span::styled("z", BADGE),
        Span::raw("oom "),
    ]);
    let words = Words {
        left: None,
        right: Some([word.clone(), Line::from(" z ")]),
    };
    let node = Node {
        focus: FOCUS,
        words: Some(&words),
        ..node()
    };
    let area = Rect::new(3, 2, 14, 3);
    let (buffer, placed) = draw(&node, area);
    let at = placed.right;
    assert_eq!(usize::from(at.width), word.width());
    let inks: Vec<_> = cells(&buffer, at).iter().map(|cell| cell.fg).collect();
    let own = |span: &Span| span.style.fg.unwrap_or(Color::Reset);
    let spans = word.spans.iter();
    let expected: Vec<_> = spans
        .flat_map(|span| vec![own(span); span.width()])
        .collect();
    assert_eq!(inks, expected);
    for x in [at.x - 1, at.right()] {
        assert_eq!(buffer[(x, at.y)].symbol(), "─", "{x}");
        assert_eq!(buffer[(x, at.y)].fg, FOCUS.fg.unwrap(), "{x}");
    }
}

#[test]
fn the_overflow_note_is_dim_and_the_border_beside_it_is_not() {
    let node = Node {
        overflow: "+1 more",
        ..node()
    };
    let area = Rect::new(3, 2, 16, 3);
    let note = node.laid(area).border.note;
    let (buffer, _) = draw(&node, area);
    assert!(!note.is_empty());
    for cell in cells(&buffer, note) {
        assert!(cell.modifier.contains(Modifier::DIM));
    }
    for x in [note.x - 1, note.right()] {
        assert!(!buffer[(x, note.y)].modifier.contains(Modifier::DIM), "{x}");
    }
}

#[test]
fn a_title_takes_the_label_style_spaces_too_and_the_border_does_not() {
    for (wide, cap) in [(14, usize::MAX), (14, 3), (6, usize::MAX), (2, usize::MAX)] {
        let node = Node {
            title: "lowpass",
            cap,
            label: LABEL,
            ..node()
        };
        let area = Rect::new(3, 2, wide, 3);
        let title = node.laid(area).title;
        let (buffer, _) = draw(&node, area);
        // a space either side
        let shown = title.head.chars().count() + title.mark.chars().count() + 2;
        let labelled = (area.x..area.right())
            .filter(|&x| buffer[(x, area.y)].fg == LABEL.fg.unwrap())
            .collect::<Vec<_>>();
        let cells = shown.min(usize::from(title.at.width)) as u16;
        let expected: Vec<_> = (title.at.x..title.at.x + cells).collect();
        assert_eq!(labelled, expected, "{wide} {cap}");
    }
}

#[test]
fn the_border_and_the_mark_of_a_cut_take_the_focus_style() {
    let node = Node {
        focus: FOCUS,
        cut: Cut {
            right: true,
            bottom: false,
        },
        ..node()
    };
    let area = Rect::new(3, 2, 12, 3);
    let (x, y) = node.laid(area).mark.unwrap();
    let (buffer, _) = draw(&node, area);
    assert_eq!(buffer[(x, y)].symbol(), "›");
    for cell in [(x, y), (area.x, area.y), (area.x, area.bottom() - 1)] {
        assert_eq!(buffer[cell].fg, FOCUS.fg.unwrap(), "{cell:?}");
    }
}

#[test]
fn a_dim_row_dims_its_key_and_value() {
    let width = 12;
    let dim = Row {
        dim: true,
        ..Row::pair("a", "A4")
    };
    let rows = [dim, Row::pair("g", "E5")];
    let mut buffer = Buffer::empty(Rect::new(0, 0, width, 2));
    for (y, row) in (0..).zip(&rows) {
        row.draw(0, y, width, &mut buffer);
    }
    let value = rows[0].value(usize::from(width)).at as u16;
    for x in [0, value, width - 1] {
        assert!(buffer[(x, 0)].modifier.contains(Modifier::DIM), "{x}");
        assert!(!buffer[(x, 1)].modifier.contains(Modifier::DIM), "{x}");
    }
}
