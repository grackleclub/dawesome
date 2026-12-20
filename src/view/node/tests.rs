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
    Monitor::Scope,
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

fn tiny(monitor: Monitor) -> Tiny<'static> {
    Tiny {
        monitor,
        wave: &SQUARE,
        amplitudes: &[1.0; 65],
        level: 1.0,
        clipped: false,
        reading: Some("A4+3 440.0"),
        floor_db: -60.0,
    }
}

fn drawn(monitors: &[Monitor], body: &[String], width: u16, height: u16) -> Buffer {
    let area = Rect::new(0, 0, width, height);
    let mut buffer = Buffer::empty(area);
    Node {
        title: "morph",
        focus: Style::new(),
        caption: "A4 440.0",
        body,
        monitors,
        keys: &KEYS,
        badge: BADGE,
        tiny: &|monitor| tiny(monitor),
        spectrum: 50,
    }
    .render(area, &mut buffer);
    buffer
}

fn row(buffer: &Buffer, y: u16, from: u16, to: u16) -> String {
    (from..to).map(|x| buffer[(x, y)].symbol()).collect()
}

fn braille(buffer: &Buffer, x: u16, y: u16) -> bool {
    let cell = buffer[(x, y)].symbol().chars().next().unwrap_or(' ');
    ('\u{2801}'..='\u{28ff}').contains(&cell)
}

#[test]
fn small_is_a_box_with_its_title_words_two_graph_rows_and_caption() {
    let buffer = drawn(&ALL, &[], 80, 5);
    assert_eq!(row(&buffer, 0, 0, 8), "┌ morph ");
    assert_eq!(buffer[(79, 0)].symbol(), "┐");
    assert_eq!(row(&buffer, 4, 0, 11), "└ A4 440.0 ");
    assert_eq!(buffer[(79, 4)].symbol(), "┘");
    // gain first, then each word two cells past the last column
    assert_eq!(row(&buffer, 1, 2, 6), "gain");
    assert_eq!(row(&buffer, 1, 8, 20), "oscilloscope");
    assert_eq!(row(&buffer, 1, 30, 42), "spectrograph");
    assert_eq!(row(&buffer, 1, 52, 57), "tuner");
    // two rows of graph under the words
    for y in [2, 3] {
        assert_eq!(buffer[(3, y)].symbol(), "█", "{y}");
        assert!(braille(&buffer, 8, y), "{y}");
        assert_eq!(buffer[(30, y)].symbol(), "█", "{y}");
    }
    assert_eq!(row(&buffer, 2, 53, 57), "A4+3");
    assert_eq!(row(&buffer, 3, 52, 57), "440.0");
}

#[test]
fn a_word_highlights_its_key_where_it_appears() {
    let buffer = drawn(&ALL, &[], 80, 5);
    assert_eq!(buffer[(2, 1)].fg, Color::Blue);
    assert_ne!(buffer[(3, 1)].fg, Color::Blue);
    // the o of oscilloscope is its first letter, the s of spectrograph too
    assert_eq!(buffer[(8, 1)].fg, Color::Blue);
    assert_ne!(buffer[(9, 1)].fg, Color::Blue);
    assert_eq!(buffer[(30, 1)].fg, Color::Blue);
    assert_eq!(buffer[(52, 1)].fg, Color::Blue);
}

#[test]
fn small_shows_only_the_monitors_it_has() {
    let buffer = drawn(&[Monitor::Gain, Monitor::Tuner], &[], 40, 5);
    assert_eq!(row(&buffer, 1, 2, 6), "gain");
    assert_eq!(row(&buffer, 1, 8, 13), "tuner");
}

#[test]
fn small_without_monitors_lists_its_body() {
    let body = ["oct +0".to_string(), "last  a".to_string()];
    let buffer = drawn(&[], &body, 20, 5);
    assert_eq!(row(&buffer, 1, 2, 8), "oct +0");
    assert_eq!(row(&buffer, 2, 2, 9), "last  a");
}

#[test]
fn small_width_fits_its_widest_part() {
    let body = ["minilogue".to_string()];
    // a pad and a border each side
    assert_eq!(width("midi", "", &body, &[]), 13);
    assert_eq!(width("midi", "", &[], &[Monitor::Gain]), 10);
    assert_eq!(
        width("midi", "", &[], &ALL),
        4 + 4 + 2 + 20 + 2 + 20 + 2 + 6
    );
}

#[test]
fn large_boxes_gain_left_scope_and_tuner_over_spectrograph() {
    let buffer = drawn(&ALL, &[], 64, 16);
    assert_eq!(row(&buffer, 0, 0, 8), "┌ morph ");
    assert_eq!(row(&buffer, 0, 53, 64), " A4 440.0 ┐");
    // gain: eight wide at the left edge, the full inner height
    assert_eq!(row(&buffer, 1, 1, 9), "┌ gain ┐");
    assert_eq!(buffer[(1, 14)].symbol(), "└");
    assert_eq!(buffer[(4, 13)].symbol(), "█");
    // oscilloscope beside it, the tuner fifteen wide at the right
    assert_eq!(row(&buffer, 1, 9, 25), "┌ oscilloscope ─");
    assert_eq!(row(&buffer, 1, 48, 57), "┌ tuner ─");
    assert_eq!(buffer[(62, 1)].symbol(), "┐");
    assert!(braille(&buffer, 10, 2));
    // the spectrograph under both, half the inner height
    assert_eq!(row(&buffer, 8, 9, 25), "┌ spectrograph ─");
    assert_eq!(buffer[(62, 14)].symbol(), "┘");
    assert_eq!(buffer[(63, 15)].symbol(), "┘");
}

#[test]
fn large_titles_highlight_each_key() {
    let buffer = drawn(&ALL, &[], 64, 16);
    assert_eq!(buffer[(3, 1)].fg, Color::Blue);
    assert_eq!(buffer[(11, 1)].fg, Color::Blue);
    assert_eq!(buffer[(50, 1)].fg, Color::Blue);
    assert_eq!(buffer[(11, 8)].fg, Color::Blue);
}

#[test]
fn large_lets_the_rest_fill_a_missing_monitor() {
    let buffer = drawn(&[Monitor::Scope], &[], 64, 16);
    assert_eq!(row(&buffer, 1, 1, 17), "┌ oscilloscope ─");
    assert_eq!(buffer[(62, 1)].symbol(), "┐");
    assert_eq!(buffer[(1, 14)].symbol(), "└");
    let buffer = drawn(&[Monitor::Gain, Monitor::Spectrum], &[], 64, 16);
    assert_eq!(row(&buffer, 1, 9, 25), "┌ spectrograph ─");
    assert_eq!(buffer[(9, 14)].symbol(), "└");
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
                caption: "a long caption",
                body: &body,
                monitors: &ALL,
                keys: &KEYS,
                badge: BADGE,
                tiny: &|monitor| tiny(monitor),
                spectrum: 50,
            }
            .render(area, &mut buffer);
        }
    }
}
