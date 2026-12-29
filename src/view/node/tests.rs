//! Most tests here read what the node decided: its size, its title, how
//! its inside divides, and what its bottom border holds. `drawn` snapshots
//! the characters, and `ink` checks what a style means at a cell those
//! decisions name.

use ratatui::style::Color;

use super::*;
use crate::view::monitor::Tiny;
use crate::view::widgets::tuner::Reading;

mod bottom;
mod drawn;
mod ink;
mod laid;
mod rows;
mod size;
mod stack;
mod titles;
mod zoomed;

const BADGE: Style = Style::new().fg(Color::Blue);
const FOCUS: Style = Style::new().fg(Color::Green);

const KEYS: [Option<Key>; Monitor::COUNT] = [
    Some(Key::Char('o')),
    Some(Key::Char('s')),
    Some(Key::Char('p')),
    Some(Key::Char('P')),
    Some(Key::Char('t')),
];

/// In drawing order, which is not the order titles index by.
const EVERY: [Monitor; Monitor::COUNT] = [
    Monitor::Peak,
    Monitor::Oscilloscope,
    Monitor::Spectrum,
    Monitor::PeakHistory,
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

/// The border words a tapped node takes, each in full and as its key.
const LEFT: [&str; 2] = [" instrument ", " i "];
const RIGHT: [&str; 2] = [" zoom ", " z "];

/// A small node showing nothing but its title. A test sets the fields
/// it is about.
fn node() -> Node<'static> {
    Node {
        title: TITLE,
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
        cut: Cut::default(),
        words: None,
        overflow: "",
    }
}

fn words(left: bool, right: bool) -> Words<'static> {
    Words {
        left: left.then(|| LEFT.map(Line::from)),
        right: right.then(|| RIGHT.map(Line::from)),
    }
}

/// The area a small node asks for, off the corner so a test tells a cell
/// from the area's start from one from the buffer's.
fn asked(title: &str, body: &[Row], monitors: &[Monitor]) -> Rect {
    let wide = width(title.chars().count(), body, monitors);
    Rect::new(3, 2, wide as u16, height(body, monitors))
}

/// What is inside `area`'s border.
fn inside(area: Rect) -> Rect {
    Block::bordered().inner(area)
}

fn within(part: Rect, whole: Rect) -> bool {
    part.is_empty() || part.intersection(whole) == part
}

/// `node` drawn in a buffer of `area`'s right and bottom, so a write
/// past those panics.
fn draw(node: &Node, area: Rect) -> (Buffer, Placed) {
    let mut buffer = Buffer::empty(Rect::new(0, 0, area.right(), area.bottom()));
    let placed = node.draw(area, &mut buffer);
    (buffer, placed)
}
