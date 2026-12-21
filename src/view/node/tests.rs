use ratatui::style::Color;

use super::*;

const BADGE: Style = Style::new().fg(Color::Blue);
const KEYS: [Option<Key>; 4] = [
    Some(Key::Char('o')),
    Some(Key::Char('s')),
    Some(Key::Char('g')),
    Some(Key::Char('t')),
];
const ALL: [Monitor; 4] = [
    Monitor::Gain,
    Monitor::Oscilloscope,
    Monitor::Spectrograph,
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

fn tiny(monitor: Monitor) -> Tiny<'static> {
    Tiny {
        monitor,
        wave: &SQUARE,
        amplitudes: &[1.0; 65],
        level: 1.0,
        clipped: false,
        reading: Some("A4+3 440.0"),
        floor_db: -60.0,
        quiet: Color::Blue,
    }
}

fn drawn_at(monitors: &[Monitor], body: &[String], large: bool, w: u16, h: u16) -> Buffer {
    let area = Rect::new(0, 0, w, h);
    let mut buffer = Buffer::empty(area);
    Node {
        title: "morph",
        focus: Style::new(),
        label: Style::new(),
        caption: "A4 440.0",
        body,
        monitors,
        keys: &KEYS,
        badge: BADGE,
        tiny: &|monitor| tiny(monitor),
        spectrum: 50,
        large,
        words: None,
    }
    .render(area, &mut buffer);
    buffer
}

/// A small `w` wide box with no caption, `word` on its bottom border, or
/// ` m ` short of room.
fn worded(w: u16, word: &Line<'static>) -> Buffer {
    let words = Words {
        left: None,
        right: [word.clone(), Line::from(" m ")],
    };
    let area = Rect::new(0, 0, w, 3);
    let mut buffer = Buffer::empty(area);
    Node {
        title: "o",
        focus: Style::new().fg(Color::Green),
        label: Style::new(),
        caption: "",
        body: &[],
        monitors: &[],
        keys: &KEYS,
        badge: BADGE,
        tiny: &|monitor| tiny(monitor),
        spectrum: 50,
        large: false,
        words: Some(&words),
    }
    .render(area, &mut buffer);
    buffer
}

#[test]
fn the_word_ends_the_bottom_border_one_cell_in() {
    let word = Line::from(vec![
        Span::raw(" "),
        Span::styled("m", BADGE),
        Span::raw("aximize "),
    ]);
    let buffer = worded(16, &word);
    assert_eq!(row(&buffer, 2, 0, 16), "└─── maximize ─┘");
    // its letters plain, its key in the badge, the border in its own
    assert_eq!(buffer[(5, 2)].fg, Color::Blue);
    assert_eq!(buffer[(6, 2)].fg, Color::Reset);
    assert_eq!(buffer[(14, 2)].fg, Color::Green);
    assert_eq!(buffer[(3, 2)].fg, Color::Green);
}

#[test]
fn a_narrow_box_shortens_the_word_then_drops_it() {
    let word = Line::from(" maximize ");
    // the word, both corners and a cell of border each side
    let buffer = worded(14, &word);
    assert_eq!(row(&buffer, 2, 0, 14), "└─ maximize ─┘");
    // short of it, its key alone; short of that, nothing
    let buffer = worded(13, &word);
    assert_eq!(row(&buffer, 2, 0, 13), format!("└{} m ─┘", "─".repeat(7)));
    let buffer = worded(7, &word);
    assert_eq!(row(&buffer, 2, 0, 7), "└─ m ─┘");
    let buffer = worded(6, &word);
    assert_eq!(row(&buffer, 2, 0, 6), format!("└{}┘", "─".repeat(4)));
}

/// A small `w` wide box captioned `A4 440`, with `esc` and `maximize`.
fn captioned(w: u16) -> String {
    let area = Rect::new(0, 0, w, 3);
    let mut buffer = Buffer::empty(area);
    let words = Words {
        left: Some([Line::from(" esc "), Line::from(" esc ")]),
        right: [Line::from(" maximize "), Line::from(" m ")],
    };
    Node {
        title: "o",
        focus: Style::new(),
        label: Style::new(),
        caption: "A4 440",
        body: &[],
        monitors: &[],
        keys: &KEYS,
        badge: BADGE,
        tiny: &|monitor| tiny(monitor),
        spectrum: 50,
        large: false,
        words: Some(&words),
    }
    .render(area, &mut buffer);
    row(&buffer, 2, 0, w)
}

#[test]
fn the_words_keep_clear_of_the_caption() {
    // a cell of border past the caption, then the left word
    assert_eq!(captioned(28), "└ A4 440 ─ esc ─ maximize ─┘");
    assert_eq!(
        captioned(27),
        format!("└ A4 440 ─ esc {} m ─┘", "─".repeat(7))
    );
    assert_eq!(captioned(21), "└ A4 440 ─ esc ─ m ─┘");
    assert_eq!(captioned(20), format!("└ A4 440 {}┘", "─".repeat(10)));
}

/// A small node in exactly the cells it asks for.
fn small(monitors: &[Monitor], body: &[String]) -> Buffer {
    let w = width("morph", "A4 440.0", body, monitors);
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
fn small_stacks_gain_beside_scope_spectrograph_and_tuner() {
    let buffer = small(&ALL, &[]);
    assert_eq!(buffer.area, Rect::new(0, 0, 29, 9));
    assert_eq!(row(&buffer, 0, 0, 8), "┌ morph ");
    assert_eq!(buffer[(28, 0)].symbol(), "┐");
    assert_eq!(row(&buffer, 1, 0, 19), "│gain│ oscilloscope");
    assert_eq!(buffer[(28, 1)].symbol(), "│");
    for y in [2, 3] {
        assert_eq!(row(&buffer, y, 0, 7), "│ ██ │ ", "{y}");
        assert!(braille(&buffer, 7, y), "{y}");
    }
    assert_eq!(row(&buffer, 4, 0, 19), "│ ██ │ spectrograph");
    for y in [5, 6] {
        assert_eq!(buffer[(7, y)].symbol(), "█", "{y}");
    }
    // the tuner's reading ends a pad short of the border
    assert_eq!(row(&buffer, 7, 0, 29), "│ ██ │ tuner    A4+3  440.0 │");
    assert_eq!(row(&buffer, 8, 0, 11), "└ A4 440.0 ");
    assert_eq!(buffer[(28, 8)].symbol(), "┘");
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
    assert_eq!(buffer.area, Rect::new(0, 0, 24, 5));
    assert_eq!(row(&buffer, 1, 0, 14), "│ oscilloscope");
    assert_eq!(buffer[(0, 4)].symbol(), "└");
    let buffer = small(&[Monitor::Gain, Monitor::Tuner], &[]);
    assert_eq!(buffer.area, Rect::new(0, 0, 29, 5));
    assert_eq!(row(&buffer, 1, 0, 12), "│gain│ tuner");
    assert_eq!(row(&buffer, 3, 0, 6), "│ ██ │");
}

#[test]
fn small_without_monitors_lists_its_body() {
    let body = ["oct +0".to_string(), "last  a".to_string()];
    let buffer = small(&[], &body);
    assert_eq!(buffer.area.height, 4);
    assert_eq!(row(&buffer, 1, 0, 8), "│ oct +0");
    assert_eq!(row(&buffer, 2, 0, 9), "│ last  a");
    assert_eq!(buffer[(0, 3)].symbol(), "└");
}

#[test]
fn small_size_fits_its_parts() {
    let body = ["minilogue".to_string()];
    assert_eq!(width("midi", "", &body, &[]), 13);
    assert_eq!(width("midi", "", &[], &ALL), 29);
    assert_eq!(width("midi", "", &[], &[Monitor::Oscilloscope]), 24);
    assert_eq!(height(&body, &[]), 3);
    assert_eq!(height(&[], &[]), 3);
    assert_eq!(height(&[], &ALL), 9);
    assert_eq!(height(&[], &[Monitor::Gain, Monitor::Oscilloscope]), 5);
    assert_eq!(height(&[], &[Monitor::Oscilloscope, Monitor::Tuner]), 6);
    assert_eq!(height(&[], &[Monitor::Gain, Monitor::Tuner]), 5);
}

#[test]
fn large_boxes_gain_left_and_stacks_the_rest() {
    let buffer = large(&ALL, 64, 17);
    assert_eq!(row(&buffer, 0, 0, 8), "┌ morph ");
    assert_eq!(row(&buffer, 0, 53, 64), " A4 440.0 ┐");
    // gain: eight wide at the left edge, the full inner height
    assert_eq!(row(&buffer, 1, 1, 9), "┌ gain ┐");
    assert_eq!(buffer[(1, 15)].symbol(), "└");
    assert_eq!(row(&buffer, 14, 2, 8), "  ██  ");
    // the oscilloscope and spectrograph share the height over the tuner
    assert_eq!(row(&buffer, 1, 9, 25), "┌ oscilloscope ─");
    assert_eq!(buffer[(62, 1)].symbol(), "┐");
    assert!(braille(&buffer, 10, 2));
    assert_eq!(row(&buffer, 7, 9, 25), "┌ spectrograph ─");
    assert_eq!(buffer[(10, 8)].symbol(), "█");
    assert_eq!(row(&buffer, 13, 9, 18), "┌ tuner ─");
    assert_eq!(row(&buffer, 14, 50, 63), " A4+3  440.0│");
    assert_eq!(buffer[(62, 15)].symbol(), "┘");
    assert_eq!(buffer[(63, 16)].symbol(), "┘");
}

#[test]
fn large_titles_highlight_each_key() {
    let buffer = large(&ALL, 64, 17);
    assert_eq!(buffer[(3, 1)].fg, Color::Blue);
    assert_eq!(buffer[(11, 1)].fg, Color::Blue);
    assert_eq!(buffer[(11, 7)].fg, Color::Blue);
    assert_eq!(buffer[(11, 13)].fg, Color::Blue);
}

#[test]
fn large_lets_the_rest_fill_a_missing_monitor() {
    let buffer = large(&[Monitor::Oscilloscope], 64, 17);
    assert_eq!(row(&buffer, 1, 1, 17), "┌ oscilloscope ─");
    assert_eq!(buffer[(62, 1)].symbol(), "┐");
    assert_eq!(buffer[(1, 15)].symbol(), "└");
    let buffer = large(&[Monitor::Gain, Monitor::Spectrograph], 64, 17);
    assert_eq!(row(&buffer, 1, 9, 25), "┌ spectrograph ─");
    assert_eq!(buffer[(9, 15)].symbol(), "└");
    let buffer = large(&[Monitor::Oscilloscope, Monitor::Tuner], 64, 17);
    assert_eq!(buffer[(1, 12)].symbol(), "└");
    assert_eq!(row(&buffer, 13, 1, 10), "┌ tuner ─");
}

#[test]
fn any_size_draws_without_panic() {
    for width in 0..40 {
        for height in 0..12 {
            let area = Rect::new(3, 2, width, height);
            let mut buffer = Buffer::empty(Rect::new(0, 0, 50, 20));
            let body = ["oct +0".to_string()];
            Node {
                title: "a long title",
                focus: Style::new(),
                label: Style::new(),
                caption: "a long caption",
                body: &body,
                monitors: &ALL,
                keys: &KEYS,
                badge: BADGE,
                tiny: &|monitor| tiny(monitor),
                spectrum: 50,
                large: height > 6,
                words: Some(&Words {
                    left: Some([Line::from(" esc "), Line::from(" e ")]),
                    right: [Line::from(" maximize "), Line::from(" m ")],
                }),
            }
            .render(area, &mut buffer);
        }
    }
}
