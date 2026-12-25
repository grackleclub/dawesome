//! A MIDI input's piano strip: two octaves, C to C, a cell per key.

use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};

use crate::spec::Names;
use crate::view::look::Look;
use crate::view::node::Row;

/// Keys across, C to C.
pub(super) const KEYS: usize = 25;
const OCTAVE: usize = 12;
/// The black keys in an octave, by tones above C.
const BLACK: [usize; 5] = [1, 3, 6, 8, 10];

/// How a key of the strip is lit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Lit {
    Off,
    /// a held note inside the strip
    Pressed,
    /// a held note above the strip, folded down onto its top octave
    Above,
    /// a held note below the strip, folded up onto its bottom octave
    Below,
}

/// The lowest and highest octave a strip may start at, so its two octaves
/// stay within MIDI's notes.
const REACH: (i8, i8) = (-1, 7);

/// Where a strip set to start at `octave` starts once the keyboard's octave
/// keys have moved `shift` octaves from where they began.
pub(super) fn shifted(octave: i8, shift: i32) -> i8 {
    let (low, high) = REACH;
    let at = (i32::from(octave) + shift).clamp(low.into(), high.into());
    i8::try_from(at).unwrap_or(octave)
}

/// The note the strip's first key plays: octave 4 starts at C4, 60.
fn start(octave: i8) -> i32 {
    OCTAVE as i32 * (i32::from(octave) + 1)
}

/// Each key's light, from `down`, bit `n` set while note `n` is held.
pub(super) fn lit(down: u128, octave: i8) -> [Lit; KEYS] {
    let start = start(octave);
    let mut lit = [Lit::Off; KEYS];
    let held = (0..128).filter(|&note| down & 1 << note != 0);
    for note in held {
        let at = note - start;
        let (index, kind) = match at {
            at if at < 0 => (at.rem_euclid(OCTAVE as i32), Lit::Below),
            at if at >= KEYS as i32 => {
                let tone = at.rem_euclid(OCTAVE as i32);
                // the top C has a key of its own above the octave
                let index = if tone == 0 {
                    KEYS as i32 - 1
                } else {
                    OCTAVE as i32 + tone
                };
                (index, Lit::Above)
            }
            at => (at, Lit::Pressed),
        };
        let key = &mut lit[index as usize];
        if *key != Lit::Pressed {
            *key = kind;
        }
    }
    lit
}

/// The strip's three rows: two of every key, then one of the white keys
/// alone, each held key in its light's color.
pub(super) fn rows(down: u128, octave: i8, look: &Look) -> [Row; 3] {
    let c = &look.color;
    let lit = lit(down, octave);
    let row = |lower: bool| {
        let spans: Vec<Span<'static>> = (0..KEYS)
            .map(|i| {
                let black = BLACK.contains(&(i % OCTAVE));
                let ink: Color = match lit[i] {
                    Lit::Off if black => c.key_black,
                    Lit::Off => c.key_white,
                    Lit::Pressed => c.key_pressed,
                    Lit::Above => c.key_above,
                    Lit::Below => c.key_below,
                };
                let cell = if lower && black { " " } else { "█" };
                Span::styled(cell, Style::new().fg(ink))
            })
            .collect();
        Row::styled(Line::from(spans).style(Style::new().bg(c.key_background)))
    };
    [row(false), row(false), row(true)]
}

/// The row under the strip naming its first two Cs, each under its key.
pub(super) fn labels(octave: i8, names: &Names) -> Row {
    let name = |note: i32| {
        u8::try_from(note)
            .ok()
            .and_then(|note| names.name(note))
            .map_or_else(|| note.to_string(), str::to_string)
    };
    let low = start(octave);
    Row::line(format!(
        "{:<OCTAVE$}{}",
        name(low),
        name(low + OCTAVE as i32)
    ))
}

#[cfg(test)]
mod tests;
