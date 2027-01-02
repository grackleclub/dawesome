use ratatui::style::{Color, Modifier};

use super::*;
use crate::view::monitor::{Tinies, Tiny};
use crate::view::widgets::tuner::Reading;

const BADGE: Style = Style::new().fg(Color::Blue);
const KEYS: [Option<Key>; Monitor::COUNT] = [
    Some(Key::Char('o')),
    Some(Key::Char('s')),
    Some(Key::Char('p')),
    Some(Key::Char('P')),
    Some(Key::Char('t')),
];
const ALL: [Monitor; 4] = [
    Monitor::Peak,
    Monitor::Oscilloscope,
    Monitor::Spectrum,
    Monitor::Tuner,
];

/// A full-scale square wave, which a scope draws top to bottom.
const SQUARE: [f32; 32] = {
    let mut wave = [1.0; 32];
    let mut i = 1;
    while i < 32 {
        wave[i] = -1.0;
        i += 2;
    }
    wave
};

const TINIES: Tinies<'static> = [
    Tiny::Scope {
        wave: &SQUARE,
        trace: Color::Green,
        grid: Color::DarkGray,
    },
    Tiny::Spectrum {
        amplitudes: &[1.0; 65],
        floor_db: -60.0,
        bars: Color::Cyan,
        floor: Color::Cyan,
    },
    Tiny::Peak {
        level: 1.0,
        clipped: false,
        quiet: Color::Blue,
        ink: Color::Green,
        warn: Color::Yellow,
        warn_at: 1.0,
        clip: Color::Red,
    },
    Tiny::PeakHistory {
        frames: [&[], &[]],
        ink: Color::Green,
        clip: Color::Red,
        quiet: Color::Blue,
    },
    crate::view::monitor::tuner_tiny(
        Some(Reading {
            note: 69,
            cents: 3.0,
            hz: 440.0,
        }),
        Some("A4"),
    ),
];

const TITLE: &str = "morph";

fn drawn_at(monitors: &[Monitor], body: &[Row], large: bool, w: u16, h: u16) -> Buffer {
    placed_at(monitors, body, large, w, h).0
}

fn placed_at(m: &[Monitor], body: &[Row], large: bool, w: u16, h: u16) -> (Buffer, Placed) {
    let area = Rect::new(0, 0, w, h);
    let mut buffer = Buffer::empty(area);
    let placed = Node {
        title: TITLE,
        cap: usize::MAX,
        focus: Style::new(),
        label: Style::new(),
        body,
        monitors: m,
        hidden: &[],
        keys: &KEYS,
        badge: BADGE,
        tinies: &TINIES,
        spectrum: 50,
        large,
        cut: Default::default(),
        words: None,
        overflow: "",
    }
    .draw(area, &mut buffer);
    (buffer, placed)
}

/// A small `w` wide box, `word` on its bottom border.
fn worded(w: u16, word: &Line<'static>) -> Buffer {
    let words = Words {
        left: None,
        right: Some([word.clone(), Line::from(" z ")]),
    };
    let area = Rect::new(0, 0, w, 3);
    let mut buffer = Buffer::empty(area);
    Node {
        title: "o",
        cap: usize::MAX,
        focus: Style::new().fg(Color::Green),
        label: Style::new(),
        body: &[],
        monitors: &[],
        hidden: &[],
        keys: &KEYS,
        badge: BADGE,
        tinies: &TINIES,
        spectrum: 50,
        large: false,
        cut: Default::default(),
        words: Some(&words),
        overflow: "",
    }
    .render(area, &mut buffer);
    buffer
}

#[test]
fn the_word_ends_the_bottom_border_one_cell_in() {
    let word = Line::from(vec![
        Span::raw(" "),
        Span::styled("z", BADGE),
        Span::raw("oom "),
    ]);
    let buffer = worded(12, &word);
    assert_eq!(row(&buffer, 2, 0, 12), "└─── zoom ─┘");
    // its letters plain, its key in the badge, the border in its own
    assert_eq!(buffer[(5, 2)].fg, Color::Blue);
    assert_eq!(buffer[(6, 2)].fg, Color::Reset);
    assert_eq!(buffer[(10, 2)].fg, Color::Green);
    assert_eq!(buffer[(3, 2)].fg, Color::Green);
}

#[test]
fn a_narrow_box_shortens_the_word_then_drops_it() {
    let word = Line::from(" zoom ");
    // the word, both corners and a cell of border each side
    let buffer = worded(10, &word);
    assert_eq!(row(&buffer, 2, 0, 10), "└─ zoom ─┘");
    // short of it, its key alone; short of that, nothing
    let buffer = worded(9, &word);
    assert_eq!(row(&buffer, 2, 0, 9), format!("└{} z ─┘", "─".repeat(3)));
    let buffer = worded(7, &word);
    assert_eq!(row(&buffer, 2, 0, 7), "└─ z ─┘");
    let buffer = worded(6, &word);
    assert_eq!(row(&buffer, 2, 0, 6), format!("└{}┘", "─".repeat(4)));
}

fn small(monitors: &[Monitor], body: &[Row]) -> Buffer {
    small_placed(monitors, body).0
}

/// A small node at the size it asks for, and what it placed.
fn small_placed(monitors: &[Monitor], body: &[Row]) -> (Buffer, Placed) {
    let w = width(TITLE.len(), body, monitors);
    let h = height(body, monitors);
    placed_at(monitors, body, false, w as u16, h)
}

fn text(buffer: &Buffer, at: Rect) -> String {
    row(buffer, at.y, at.x, at.right())
}

/// The rows under `monitor`'s title in a small node's stack,
/// from the title's column to the right border.
fn graph(buffer: &Buffer, placed: &Placed, monitor: Monitor) -> Vec<String> {
    let at = placed.titles[monitor as usize];
    (at.y + 1..at.y + word(monitor).1)
        .map(|y| row(buffer, y, at.x, buffer.area.right() - 1))
        .collect()
}

/// Whether a full bar runs under the peak's name to the bottom border.
fn peak_bar(buffer: &Buffer, placed: &Placed) -> bool {
    let at = placed.titles[Monitor::Peak as usize];
    (at.y + 1..buffer.area.bottom() - 1).all(|y| text(buffer, Rect { y, ..at }).contains('█'))
}

fn is_braille(cell: char) -> bool {
    ('\u{2801}'..='\u{28ff}').contains(&cell)
}

fn large(monitors: &[Monitor], w: u16, h: u16) -> Buffer {
    drawn_at(monitors, &[], true, w, h)
}

fn row(buffer: &Buffer, y: u16, from: u16, to: u16) -> String {
    (from..to).map(|x| buffer[(x, y)].symbol()).collect()
}

fn braille(buffer: &Buffer, x: u16, y: u16) -> bool {
    let cell = buffer[(x, y)].symbol().chars().next().unwrap_or(' ');
    is_braille(cell)
}

#[test]
fn small_stacks_peak_beside_scope_spectrum_and_tuner() {
    let (buffer, placed) = small_placed(&ALL, &[]);
    let area = buffer.area;
    let inner = Rect::new(1, 1, area.width - 2, area.height - 2);
    let at = |monitor: Monitor| placed.titles[monitor as usize];
    assert!(row(&buffer, 0, 0, area.width).contains(TITLE));
    for monitor in ALL {
        let name = at(monitor);
        assert_eq!(text(&buffer, name), word(monitor).0, "{monitor:?}");
        assert_eq!(name.intersection(inner), name, "{monitor:?}");
    }
    // drawing order, which is not the order titles index by
    let stack = [Monitor::Oscilloscope, Monitor::Spectrum, Monitor::Tuner];
    let peak = at(Monitor::Peak);
    assert_eq!(peak.y, at(stack[0]).y);
    assert!(peak_bar(&buffer, &placed));
    for monitor in stack {
        assert!(peak.right() <= at(monitor).x, "{monitor:?}");
    }
    for pair in stack.windows(2) {
        let (over, under) = (at(pair[0]), at(pair[1]));
        assert_eq!(under.x, over.x, "{pair:?}");
        assert_eq!(under.y, over.y + word(pair[0]).1, "{pair:?}");
    }
    for line in graph(&buffer, &placed, Monitor::Oscilloscope) {
        assert!(line.contains(is_braille), "{line}");
    }
    for line in graph(&buffer, &placed, Monitor::Spectrum) {
        assert!(line.contains('█'), "{line}");
        assert!(!line.contains(is_braille), "{line}");
    }
    let tuner = graph(&buffer, &placed, Monitor::Tuner);
    assert!(tuner.iter().any(|line| line.contains("A4")), "{tuner:?}");
    // the stack is no wider than the room `width` left it
    for y in inner.top()..inner.bottom() {
        assert_eq!(buffer[(area.right() - 1, y)].symbol(), "│", "{y}");
    }
}

#[test]
fn a_small_name_highlights_its_key() {
    let buffer = small(&ALL, &[]);
    assert_eq!(buffer[(1, 1)].fg, Color::Blue);
    assert_ne!(buffer[(2, 1)].fg, Color::Blue);
    assert_eq!(buffer[(7, 1)].fg, Color::Blue);
    assert_ne!(buffer[(8, 1)].fg, Color::Blue);
    assert_eq!(buffer[(7, 4)].fg, Color::Blue);
    assert_eq!(buffer[(7, 7)].fg, Color::Blue);
}

#[test]
fn small_grows_only_by_the_monitors_shown() {
    let (full, all) = small_placed(&ALL, &[]);
    let titled = |placed: &Placed| Monitor::ALL.map(|m| !placed.titles[m as usize].is_empty());
    let shows = |shown: &[Monitor]| Monitor::ALL.map(|m| shown.contains(&m));

    let scope = Monitor::Oscilloscope as usize;
    let (buffer, placed) = small_placed(&[Monitor::Oscilloscope], &[]);
    assert_eq!(titled(&placed), shows(&[Monitor::Oscilloscope]));
    assert!(buffer.area.width < full.area.width);
    assert!(buffer.area.height < full.area.height);
    // no peak column to its left
    assert!(placed.titles[scope].x < all.titles[scope].x);
    assert_eq!(
        text(&buffer, placed.titles[scope]),
        word(Monitor::Oscilloscope).0
    );
    let rows = graph(&buffer, &placed, Monitor::Oscilloscope);
    assert!(rows.iter().all(|line| line.contains(is_braille)));

    let shown = [Monitor::Peak, Monitor::Tuner];
    let (peak, tuner) = (Monitor::Peak as usize, Monitor::Tuner as usize);
    let (buffer, placed) = small_placed(&shown, &[]);
    assert_eq!(titled(&placed), shows(&shown));
    assert!(buffer.area.width <= full.area.width);
    assert!(buffer.area.height < full.area.height);
    // the tuner moves up to the top of the stack, beside the peak
    assert_eq!(placed.titles[tuner].y, placed.titles[peak].y);
    assert_eq!(placed.titles[tuner].x, all.titles[tuner].x);
    assert!(placed.titles[tuner].y < all.titles[tuner].y);
    assert_eq!(text(&buffer, placed.titles[tuner]), word(Monitor::Tuner).0);
    assert!(peak_bar(&buffer, &placed));
}

#[test]
fn small_without_monitors_lists_its_body() {
    let body = [Row::pair("oct", "+0"), Row::line("1 in")];
    let buffer = small(&[], &body);
    assert_eq!(buffer.area, Rect::new(0, 0, 11, 4));
    // the title is widest: the value sits at the inner right edge
    assert_eq!(row(&buffer, 1, 0, 11), "│ oct  +0 │");
    assert_eq!(row(&buffer, 2, 0, 11), "│ 1 in    │");
    assert_eq!(buffer[(0, 3)].symbol(), "└");
}

fn rows_at(rows: &[Row], width: u16) -> Buffer {
    let mut buffer = Buffer::empty(Rect::new(0, 0, width, rows.len() as u16));
    for (y, at) in rows.iter().enumerate() {
        at.draw(0, y as u16, width, &mut buffer);
    }
    buffer
}

#[test]
fn a_row_puts_its_key_left_and_its_value_right() {
    let rows = [Row::pair("cutoff", "1.2 kHz"), Row::pair("res", "0.50")];
    assert_eq!(rows[0].width(), 15);
    let buffer = rows_at(&rows, 21);
    assert_eq!(
        row(&buffer, 0, 0, 21),
        format!("cutoff{}1.2 kHz", " ".repeat(8))
    );
    assert_eq!(row(&buffer, 1, 0, 21), format!("res{}0.50", " ".repeat(14)));
}

#[test]
fn a_row_too_narrow_cuts_its_value_from_the_left() {
    let rows = [Row::pair("gate", "release")];
    assert_eq!(row(&rows_at(&rows, 9), 0, 0, 9), "gate ease");
    assert_eq!(row(&rows_at(&rows, 5), 0, 0, 5), "gate ");
    assert_eq!(row(&rows_at(&rows, 3), 0, 0, 3), "gat");
}

#[test]
fn a_dim_row_dims_its_key_and_value() {
    let dim = Row {
        dim: true,
        ..Row::pair("     a", "A4")
    };
    let buffer = rows_at(&[dim, Row::pair("     g", "E5")], 12);
    for x in [5, 10, 11] {
        assert!(buffer[(x, 0)].modifier.contains(Modifier::DIM), "{x}");
        assert!(!buffer[(x, 1)].modifier.contains(Modifier::DIM), "{x}");
    }
}

#[test]
fn small_size_fits_its_parts() {
    // wider than the title: the body sets the width
    let body = [Row::pair("gate", "release"), Row::line("minilogue")];
    let (buffer, _) = small_placed(&[], &body);
    let area = buffer.area;
    assert!(row(&buffer, 0, 0, area.width).contains(TITLE));
    for (y, part) in (1..).zip(&body) {
        let line = row(&buffer, y, 1, area.width - 1);
        assert!(line.contains(&part.key), "{line}");
        assert!(line.trim_end().ends_with(&part.value), "{line}");
    }
    assert_eq!(buffer[(0, area.height - 1)].symbol(), "└");
    // an empty node still has a row inside
    assert_eq!(height(&[], &[]), height(&body[..1], &[]));
    assert_eq!(height(&body, &[]), height(&body[..1], &[]) + 1);
    let (buffer, _) = small_placed(&[], &[]);
    assert!(row(&buffer, 0, 0, buffer.area.width).contains(TITLE));

    let sets: [&[Monitor]; 6] = [
        &ALL,
        &[Monitor::Oscilloscope],
        &[Monitor::PeakHistory],
        &[Monitor::Peak, Monitor::Oscilloscope],
        &[Monitor::Oscilloscope, Monitor::Tuner],
        &[Monitor::Peak, Monitor::Tuner],
    ];
    for shown in sets {
        let (buffer, placed) = small_placed(shown, &[]);
        let floor = buffer.area.bottom() - 1;
        for &monitor in shown {
            let (name, rows) = word(monitor);
            let at = placed.titles[monitor as usize];
            assert_eq!(text(&buffer, at), name, "{shown:?}");
            // its rows, or a peak's name and a row of bar, above the border
            assert!(at.y + rows.max(2) <= floor, "{monitor:?} of {shown:?}");
        }
        // a monitor more never makes the node smaller
        for less in 0..shown.len() {
            let fewer = &shown[..less];
            assert!(width(0, &[], fewer) <= width(0, &[], shown), "{shown:?}");
            assert!(height(&[], fewer) <= height(&[], shown), "{shown:?}");
        }
    }
}

#[test]
fn large_boxes_peak_left_and_stacks_the_rest() {
    let buffer = large(&ALL, 64, 17);
    assert_eq!(row(&buffer, 0, 0, 8), "┌ morph ");
    assert_eq!(row(&buffer, 1, 1, 9), "┌ peak ┐");
    assert_eq!(buffer[(1, 15)].symbol(), "└");
    assert_eq!(row(&buffer, 14, 2, 8), "  ██  ");
    assert_eq!(row(&buffer, 1, 9, 25), "┌ oscilloscope ─");
    assert_eq!(buffer[(62, 1)].symbol(), "┐");
    assert!(braille(&buffer, 10, 2));
    assert_eq!(row(&buffer, 7, 9, 25), "┌ spectrum ─────");
    assert_eq!(buffer[(10, 8)].symbol(), "█");
    // the tuner's box: the notes over the meter
    assert_eq!(row(&buffer, 12, 9, 18), "┌ tuner ─");
    // 52 wide: 24 of its 25 cells either side, 2 a fine cent
    assert_eq!(row(&buffer, 13, 35, 37), "A4");
    assert_eq!(row(&buffer, 13, 57, 63), " 3¢  │");
    assert_eq!(row(&buffer, 14, 10, 18), " ┼──┼──┼");
    assert_eq!(buffer[(62, 15)].symbol(), "┘");
    assert_eq!(buffer[(63, 16)].symbol(), "┘");
}

#[test]
fn large_titles_highlight_each_key() {
    let buffer = large(&ALL, 64, 17);
    assert_eq!(buffer[(3, 1)].fg, Color::Blue);
    assert_eq!(buffer[(11, 1)].fg, Color::Blue);
    assert_eq!(buffer[(11, 7)].fg, Color::Blue);
    assert_eq!(buffer[(11, 12)].fg, Color::Blue);
}

#[test]
fn large_lets_the_rest_fill_a_missing_monitor() {
    let buffer = large(&[Monitor::Oscilloscope], 64, 17);
    assert_eq!(row(&buffer, 1, 1, 17), "┌ oscilloscope ─");
    assert_eq!(buffer[(62, 1)].symbol(), "┐");
    assert_eq!(buffer[(1, 15)].symbol(), "└");
    let buffer = large(&[Monitor::Peak, Monitor::Spectrum], 64, 17);
    assert_eq!(row(&buffer, 1, 9, 25), "┌ spectrum ─────");
    assert_eq!(buffer[(9, 15)].symbol(), "└");
    let buffer = large(&[Monitor::Oscilloscope, Monitor::Tuner], 64, 17);
    assert_eq!(buffer[(1, 11)].symbol(), "└");
    assert_eq!(row(&buffer, 12, 1, 10), "┌ tuner ─");
}

#[test]
fn any_size_draws_without_panic() {
    for width in 0..40 {
        for height in 0..12 {
            let area = Rect::new(3, 2, width, height);
            let mut buffer = Buffer::empty(Rect::new(0, 0, 50, 20));
            let body = [Row::pair("oct", "+0")];
            Node {
                title: "a long title",
                cap: usize::MAX,
                focus: Style::new(),
                label: Style::new(),
                body: &body,
                monitors: &ALL,
                hidden: &[],
                keys: &KEYS,
                badge: BADGE,
                tinies: &TINIES,
                spectrum: 50,
                large: height > 6,
                cut: Default::default(),
                words: Some(&Words {
                    left: Some([Line::from(" esc "), Line::from(" e ")]),
                    right: Some([Line::from(" zoom "), Line::from(" z ")]),
                }),
                overflow: "+3 more",
            }
            .render(area, &mut buffer);
        }
    }
}

fn left_only(w: u16) -> String {
    let area = Rect::new(0, 0, w, 3);
    let mut buffer = Buffer::empty(area);
    let words = Words {
        left: Some([Line::from(" instrument "), Line::from(" i ")]),
        right: None,
    };
    Node {
        title: "o",
        cap: usize::MAX,
        focus: Style::new(),
        label: Style::new(),
        body: &[],
        monitors: &[],
        hidden: &[],
        keys: &KEYS,
        badge: BADGE,
        tinies: &TINIES,
        spectrum: 50,
        large: false,
        cut: Default::default(),
        words: Some(&words),
        overflow: "",
    }
    .render(area, &mut buffer);
    row(&buffer, 2, 0, w)
}

#[test]
fn a_left_word_alone_collapses_by_itself() {
    // a corner and a cell of border either side
    assert_eq!(left_only(16), "└─ instrument ─┘");
    assert_eq!(left_only(15), format!("└─ i {}┘", "─".repeat(9)));
    assert_eq!(left_only(7), "└─ i ─┘");
    assert_eq!(left_only(6), format!("└{}┘", "─".repeat(4)));
}

fn overflowing(w: u16, overflow: &str) -> Buffer {
    let area = Rect::new(0, 0, w, 3);
    let mut buffer = Buffer::empty(area);
    Node {
        title: "o",
        cap: usize::MAX,
        focus: Style::new(),
        label: Style::new(),
        body: &[],
        monitors: &[],
        hidden: &[],
        keys: &KEYS,
        badge: BADGE,
        tinies: &TINIES,
        spectrum: 50,
        large: false,
        cut: Default::default(),
        words: None,
        overflow,
    }
    .render(area, &mut buffer);
    buffer
}

#[test]
fn the_overflow_ends_the_bottom_border_dim_or_is_left_off() {
    // a corner and a cell of border either side
    let buffer = overflowing(13, "+1 more");
    assert_eq!(row(&buffer, 2, 0, 13), "└─ +1 more ─┘");
    assert!(buffer[(3, 2)].modifier.contains(Modifier::DIM));
    assert!(!buffer[(11, 2)].modifier.contains(Modifier::DIM));
    // too narrow: left off, never cut
    let buffer = overflowing(12, "+1 more");
    assert_eq!(row(&buffer, 2, 0, 12), format!("└{}┘", "─".repeat(10)));
    let buffer = overflowing(13, "");
    assert_eq!(row(&buffer, 2, 0, 13), format!("└{}┘", "─".repeat(11)));
}

/// A small `w` wide box titled `lowpass` cut to `cap`, its label green.
fn titled(cap: usize, w: u16) -> Buffer {
    let area = Rect::new(0, 0, w, 3);
    let mut buffer = Buffer::empty(area);
    Node {
        title: "lowpass",
        cap,
        focus: Style::new(),
        label: Style::new().fg(Color::Green),
        body: &[],
        monitors: &[],
        hidden: &[],
        keys: &KEYS,
        badge: BADGE,
        tinies: &TINIES,
        spectrum: 50,
        large: false,
        cut: Default::default(),
        words: None,
        overflow: "",
    }
    .render(area, &mut buffer);
    buffer
}

#[test]
fn a_title_past_its_cap_cuts_to_one_fewer_and_a_mark() {
    for (cap, w, top) in [
        (usize::MAX, 12, "┌ lowpass ─┐"),
        (7, 12, "┌ lowpass ─┐"),
        (6, 12, "┌ lowpa… ──┐"),
        (3, 12, "┌ lo… ─────┐"),
        (1, 12, "┌ … ───────┐"),
        (0, 12, "┌ … ───────┐"),
        // a narrow box clips it between its corners
        (usize::MAX, 6, "┌ low┐"),
        (usize::MAX, 2, "┌┐"),
    ] {
        let buffer = titled(cap, w);
        assert_eq!(row(&buffer, 0, 0, w), top, "{cap} {w}");
        // the label's style, its pads too; the border keeps its own
        if w > 2 {
            assert_eq!(buffer[(1, 0)].fg, Color::Green, "{cap} {w}");
        }
        assert_ne!(buffer[(w - 1, 0)].fg, Color::Green, "{cap} {w}");
    }
}

#[test]
fn small_names_the_peak_history_by_its_capital_key() {
    let buffer = small(&[Monitor::PeakHistory], &[]);
    assert_eq!(buffer.area.height, 5);
    assert_eq!(row(&buffer, 1, 0, 16), "│ Peak (history)");
    assert_eq!(buffer[(2, 1)].fg, Color::Blue);
    assert_ne!(buffer[(3, 1)].fg, Color::Blue);
    // two clear rows under the name, with no frames yet: the quiet mark
    // along the bottom
    assert_eq!(row(&buffer, 2, 2, 15), " ".repeat(13));
    assert_eq!(row(&buffer, 3, 2, 15), "▁".repeat(13));
    assert_eq!(buffer[(2, 3)].fg, Color::Blue);
    assert_eq!(buffer[(2, 3)].bg, Color::Reset);
}

#[test]
fn large_boxes_the_peak_history_short_under_the_graphs() {
    let buffer = large(&[Monitor::Oscilloscope, Monitor::PeakHistory], 64, 17);
    assert_eq!(row(&buffer, 1, 1, 17), "┌ oscilloscope ─");
    assert_eq!(row(&buffer, 12, 1, 19), "┌ Peak (history) ─");
    assert_eq!(buffer[(1, 15)].symbol(), "└");
}

const EVERY: [Monitor; Monitor::COUNT] = [
    Monitor::Peak,
    Monitor::Oscilloscope,
    Monitor::Spectrum,
    Monitor::PeakHistory,
    Monitor::Tuner,
];

/// The border words `trayed` draws, each in full and as its key.
const LEFT: [&str; 2] = [" instrument ", " i "];
const RIGHT: [&str; 2] = [" zoom ", " z "];

/// A small `w` wide box hiding `hidden`, a word either side unless
/// `left` is off, and what it placed.
fn trayed(
    w: u16,
    hidden: &[Monitor],
    keys: &[Option<Key>; Monitor::COUNT],
    left: bool,
) -> (Buffer, Placed) {
    let words = Words {
        left: left.then(|| LEFT.map(Line::from)),
        right: Some(RIGHT.map(Line::from)),
    };
    let area = Rect::new(0, 0, w, 3);
    let mut buffer = Buffer::empty(area);
    let placed = Node {
        title: "o",
        cap: usize::MAX,
        focus: Style::new(),
        label: Style::new(),
        body: &[],
        monitors: &[],
        hidden,
        keys,
        badge: BADGE,
        tinies: &TINIES,
        spectrum: 50,
        large: false,
        cut: Default::default(),
        words: Some(&words),
        overflow: "",
    }
    .draw(area, &mut buffer);
    (buffer, placed)
}

/// Asserts each of `tray` is placed on its own cell of the bottom border,
/// side by side in that order, the cell holding its key.
/// Returns the first cell and the last.
fn packed(
    buffer: &Buffer,
    placed: &Placed,
    keys: &[Option<Key>; Monitor::COUNT],
    tray: &[Monitor],
) -> (Rect, Rect) {
    let y = buffer.area.bottom() - 1;
    let at = |monitor: Monitor| placed.titles[monitor as usize];
    let (first, last) = (at(tray[0]), at(tray[tray.len() - 1]));
    for (x, &monitor) in (first.x..).zip(tray) {
        assert_eq!(at(monitor), Rect::new(x, y, 1, 1), "{monitor:?}");
        let Some(Key::Char(key)) = keys[monitor as usize] else {
            panic!("{monitor:?} has no key");
        };
        assert_eq!(buffer[(x, y)].symbol(), key.to_string(), "{monitor:?}");
    }
    (first, last)
}

/// Whether the border's corners and both of `trayed`'s words are whole.
fn words_whole(buffer: &Buffer, placed: &Placed, left: bool) -> bool {
    let area = buffer.area;
    let y = area.bottom() - 1;
    let (left_corner, right_corner) = (&buffer[(0, y)], &buffer[(area.right() - 1, y)]);
    let corners = left_corner.symbol() == "└" && right_corner.symbol() == "┘";
    let whole = |forms: [&str; 2], at: Rect| forms.contains(&text(buffer, at).as_str());
    let left = match left {
        true => whole(LEFT, placed.left),
        false => placed.left.is_empty(),
    };
    corners && left && whole(RIGHT, placed.right)
}

#[test]
fn the_tray_packs_every_hidden_monitors_key_between_the_words() {
    // the least a tapped node is, and one with border to spare
    for w in [TRAY as u16, TRAY as u16 + 7] {
        let (buffer, placed) = trayed(w, &EVERY, &KEYS, true);
        let (first, last) = packed(&buffer, &placed, &KEYS, &EVERY);
        assert!(placed.left.right() <= first.x, "{w}");
        assert!(last.right() <= placed.right.x, "{w}");
        assert!(words_whole(&buffer, &placed, true), "{w}");
    }
    let hidden = [Monitor::PeakHistory];
    let (buffer, placed) = trayed(40, &hidden, &KEYS, true);
    let (key, _) = packed(&buffer, &placed, &KEYS, &hidden);
    assert!(placed.left.right() <= key.x);
    assert!(key.right() <= placed.right.x);
    // room for both words in full
    assert_eq!(text(&buffer, placed.left), LEFT[0]);
    assert_eq!(text(&buffer, placed.right), RIGHT[0]);
}

#[test]
fn the_tray_takes_a_space_where_a_word_is_missing() {
    for w in [TRAY as u16, TRAY as u16 + 7] {
        let (buffer, placed) = trayed(w, &EVERY, &KEYS, false);
        let (first, last) = packed(&buffer, &placed, &KEYS, &EVERY);
        assert!(words_whole(&buffer, &placed, false), "{w}");
        assert!(last.right() <= placed.right.x, "{w}");
        // clear of the border on both sides, as a word's own spaces keep it
        assert_eq!(buffer[(first.x - 1, first.y)].symbol(), " ", "{w}");
        assert_eq!(buffer[(last.right(), last.y)].symbol(), " ", "{w}");
    }
}

#[test]
fn each_tray_key_is_placed_where_its_monitors_title_would_be() {
    let (buffer, placed) = trayed(TRAY as u16, &EVERY, &KEYS, true);
    packed(&buffer, &placed, &KEYS, &EVERY);
    // not the order titles index by
    let hidden = [Monitor::Tuner, Monitor::Oscilloscope];
    let (buffer, placed) = trayed(TRAY as u16, &hidden, &KEYS, true);
    packed(&buffer, &placed, &KEYS, &hidden);
    for monitor in EVERY {
        let empty = placed.titles[monitor as usize].is_empty();
        assert_eq!(empty, !hidden.contains(&monitor), "{monitor:?}");
    }
}

#[test]
fn a_tray_that_cannot_fit_is_left_off_and_the_words_stay() {
    let (buffer, placed) = trayed(12, &EVERY, &KEYS, true);
    assert_eq!(row(&buffer, 2, 0, 12), "└─ i ── z ─┘");
    assert_eq!(placed.titles, [Rect::default(); Monitor::COUNT]);
}

#[test]
fn a_hidden_monitor_without_a_key_has_no_place_in_the_tray() {
    let mut keys = KEYS;
    keys[Monitor::PeakHistory as usize] = None;
    keys[Monitor::Spectrum as usize] = Some(Key::Esc);
    let (buffer, placed) = trayed(TRAY as u16, &EVERY, &keys, true);
    assert_eq!(
        placed.titles[Monitor::PeakHistory as usize],
        Rect::default()
    );
    assert_eq!(placed.titles[Monitor::Spectrum as usize], Rect::default());
    // the rest close up, leaving no cell for either
    let rest = [Monitor::Peak, Monitor::Oscilloscope, Monitor::Tuner];
    let (first, last) = packed(&buffer, &placed, &keys, &rest);
    assert!(placed.left.right() <= first.x);
    assert!(last.right() <= placed.right.x);
    assert!(words_whole(&buffer, &placed, true));
}

#[test]
fn a_node_writes_nothing_outside_its_area_at_any_size() {
    let body = [Row::pair("oct", "+0")];
    let words = Words {
        left: Some([Line::from(" esc "), Line::from(" e ")]),
        right: Some([Line::from(" zoom "), Line::from(" z ")]),
    };
    let blank = Buffer::empty(Rect::new(0, 0, 20, 14));
    for (right, bottom) in [(false, false), (true, false), (false, true), (true, true)] {
        for width in 0..=12 {
            for height in 0..=8 {
                let area = Rect::new(3, 2, width, height);
                let mut buffer = blank.clone();
                Node {
                    title: "morph",
                    cap: usize::MAX,
                    focus: Style::new(),
                    label: Style::new(),
                    body: &body,
                    monitors: &ALL,
                    hidden: &[],
                    keys: &KEYS,
                    badge: BADGE,
                    tinies: &TINIES,
                    spectrum: 50,
                    large: false,
                    cut: Cut { right, bottom },
                    words: Some(&words),
                    overflow: "+3 more",
                }
                .render(area, &mut buffer);
                for at in blank.area.positions().filter(|&at| !area.contains(at)) {
                    assert_eq!(
                        buffer[at], blank[at],
                        "{at:?} {width}x{height} cut right {right} bottom {bottom}"
                    );
                }
            }
        }
    }
}
