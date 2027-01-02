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

fn drawn_at(monitors: &[Monitor], body: &[Row], large: bool, w: u16, h: u16) -> Buffer {
    let area = Rect::new(0, 0, w, h);
    let mut buffer = Buffer::empty(area);
    Node {
        title: "morph",
        cap: usize::MAX,
        focus: Style::new(),
        label: Style::new(),
        body,
        monitors,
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
    .render(area, &mut buffer);
    buffer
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
    let w = width(5, body, monitors);
    let h = height(body, monitors);
    drawn_at(monitors, body, false, w as u16, h)
}

fn large(monitors: &[Monitor], w: u16, h: u16) -> Buffer {
    drawn_at(monitors, &[], true, w, h)
}

fn row(buffer: &Buffer, y: u16, from: u16, to: u16) -> String {
    (from..to).map(|x| buffer[(x, y)].symbol()).collect()
}

fn braille(buffer: &Buffer, x: u16, y: u16) -> bool {
    let cell = buffer[(x, y)].symbol().chars().next().unwrap_or(' ');
    ('\u{2801}'..='\u{28ff}').contains(&cell)
}

#[test]
fn small_stacks_peak_beside_scope_spectrum_and_tuner() {
    let buffer = small(&ALL, &[]);
    assert_eq!(buffer.area, Rect::new(0, 0, 30, 11));
    assert_eq!(row(&buffer, 0, 0, 8), "┌ morph ");
    assert_eq!(buffer[(29, 0)].symbol(), "┐");
    assert_eq!(row(&buffer, 1, 0, 19), "│peak│ oscilloscope");
    assert_eq!(buffer[(29, 1)].symbol(), "│");
    for y in [2, 3] {
        assert_eq!(row(&buffer, y, 0, 7), "│ ██ │ ", "{y}");
        assert!(braille(&buffer, 7, y), "{y}");
    }
    assert_eq!(row(&buffer, 4, 0, 19), "│ ██ │ spectrum    ");
    for y in [5, 6] {
        assert_eq!(buffer[(7, y)].symbol(), "█", "{y}");
    }
    // named over its note and meter, like the graphs; 21 wide, ticked
    assert_eq!(row(&buffer, 7, 0, 12), "│ ██ │ tuner");
    assert_eq!(row(&buffer, 8, 7, 30), "         A4        3¢ │");
    assert_eq!(row(&buffer, 9, 7, 28), "┼┼┼┼┼┴┴┴┴┴●███┴┴┼┼┼┼┼");
    assert_eq!(buffer[(29, 10)].symbol(), "┘");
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
    let buffer = small(&[Monitor::Oscilloscope], &[]);
    assert_eq!(buffer.area, Rect::new(0, 0, 25, 5));
    assert_eq!(row(&buffer, 1, 0, 14), "│ oscilloscope");
    assert_eq!(buffer[(0, 4)].symbol(), "└");
    let buffer = small(&[Monitor::Peak, Monitor::Tuner], &[]);
    assert_eq!(buffer.area, Rect::new(0, 0, 30, 5));
    assert_eq!(row(&buffer, 1, 0, 12), "│peak│ tuner");
    assert_eq!(row(&buffer, 3, 0, 6), "│ ██ │");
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
    let body = [Row::line("minilogue")];
    assert_eq!(width(4, &body, &[]), 13);
    assert_eq!(width(0, &[Row::pair("gate", "release")], &[]), 17);
    assert_eq!(width(4, &[], &ALL), 30);
    assert_eq!(width(4, &[], &[Monitor::Oscilloscope]), 25);
    assert_eq!(height(&body, &[]), 3);
    assert_eq!(height(&[], &[]), 3);
    assert_eq!(height(&[], &ALL), 11);
    assert_eq!(height(&[], &[Monitor::Peak, Monitor::Oscilloscope]), 5);
    assert_eq!(height(&[], &[Monitor::Oscilloscope, Monitor::Tuner]), 8);
    assert_eq!(height(&[], &[Monitor::Peak, Monitor::Tuner]), 5);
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

/// A small `w` wide box hiding `hidden`, a word either side unless
/// `left` is off, and what it placed.
fn trayed(
    w: u16,
    hidden: &[Monitor],
    keys: &[Option<Key>; Monitor::COUNT],
    left: bool,
) -> (String, Placed) {
    let words = Words {
        left: left.then(|| [Line::from(" instrument "), Line::from(" i ")]),
        right: Some([Line::from(" zoom "), Line::from(" z ")]),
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
    (row(&buffer, 2, 0, w), placed)
}

#[test]
fn the_tray_packs_every_hidden_monitors_key_between_the_words() {
    assert_eq!(trayed(TRAY as u16, &EVERY, &KEYS, true).0, "└ i posPt z ┘");
    assert_eq!(trayed(20, &EVERY, &KEYS, true).0, "└─ i posPt ──── z ─┘");
    let wide = trayed(40, &[Monitor::PeakHistory], &KEYS, true).0;
    assert!(wide.starts_with("└─ instrument P ─"), "{wide}");
    assert!(wide.ends_with("─ zoom ─┘"), "{wide}");
}

#[test]
fn the_tray_takes_a_space_where_a_word_is_missing() {
    assert_eq!(trayed(TRAY as u16, &EVERY, &KEYS, false).0, "└─ posPt z ─┘");
}

#[test]
fn each_tray_key_is_placed_where_its_monitors_title_would_be() {
    let (_, placed) = trayed(TRAY as u16, &EVERY, &KEYS, true);
    for (x, monitor) in (4..).zip(EVERY) {
        assert_eq!(
            placed.titles[monitor as usize],
            Rect::new(x, 2, 1, 1),
            "{monitor:?}"
        );
    }
}

#[test]
fn a_tray_that_cannot_fit_is_left_off_and_the_words_stay() {
    let (row, placed) = trayed(12, &EVERY, &KEYS, true);
    assert_eq!(row, "└─ i ── z ─┘");
    assert_eq!(placed.titles, [Rect::default(); Monitor::COUNT]);
}

#[test]
fn a_hidden_monitor_without_a_key_has_no_place_in_the_tray() {
    let mut keys = KEYS;
    keys[Monitor::PeakHistory as usize] = None;
    keys[Monitor::Spectrum as usize] = Some(Key::Esc);
    let (row, placed) = trayed(TRAY as u16, &EVERY, &keys, true);
    assert_eq!(row, "└─ i pot z ─┘");
    assert_eq!(
        placed.titles[Monitor::PeakHistory as usize],
        Rect::default()
    );
    assert_eq!(placed.titles[Monitor::Spectrum as usize], Rect::default());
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
