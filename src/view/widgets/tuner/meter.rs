//! The tuner's meter: a bar from the note to the reading's cents, across a
//! braille track from the note below to the note above, even throughout or
//! logarithmic past a knee. In tune, the whole row lights.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

use super::Ink;
use crate::approx;
use crate::spec::Tolerances;

/// Cents at either end, a semitone; a reading past them clamps.
pub(crate) const SPAN: f32 = 100.0;
/// Where a reading turns to the next note.
const HALF: f32 = SPAN / 2.0;

/// Dots of one braille column: the left, then the right.
const FULL: [u8; 2] = [0x47, 0xB8];
const TICK: [u8; 2] = [0x44, 0xA0];
const TRACK: [u8; 2] = [0x40, 0x80];

/// A bar from the center to the reading on one row, over a track with
/// ticks at the bands' edges, the turn to the next note, and the notes
/// either side at its ends.
pub(crate) struct Meter {
    pub(crate) cents: Option<f32>,
    pub(crate) tolerances: Tolerances,
    /// cents within which the scale is even, logarithmic past them; 0 is
    /// even throughout
    pub(crate) knee: f32,
    pub(crate) ink: Ink,
}

/// Where `cents` sits from the center, -1 to 1: even within `knee` cents,
/// then logarithmic to the ends; a `knee` of 0 is even throughout.
pub(crate) fn scale(cents: f32, knee: f32) -> f32 {
    let far = if cents.abs() < SPAN {
        cents.abs()
    } else {
        SPAN
    };
    let at = if knee > 0.0 {
        approx::log2(1.0 + far / knee) / approx::log2(1.0 + SPAN / knee)
    } else {
        far / SPAN
    };
    if cents < 0.0 {
        -at
    } else {
        at
    }
}

impl Meter {
    /// The ticks' cents, left to right.
    fn ticks(&self) -> [f32; 9] {
        let Tolerances { near, off, .. } = self.tolerances;
        [-SPAN, -HALF, -off, -near, 0.0, near, off, HALF, SPAN]
    }

    /// The dot `cents` falls on: an odd count of them, so 0 has a center.
    pub(crate) fn dot(&self, cents: f32, width: u16) -> usize {
        let center = usize::from(width).saturating_sub(1);
        let from = scale(cents, self.knee) * center as f32;
        // half away from zero by hand, so either side mirrors: f32::round
        // is not in core
        let far = (from.abs() + 0.5) as usize;
        if from < 0.0 {
            center - far
        } else {
            center + far
        }
    }
}

impl Widget for Meter {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.is_empty() {
            return;
        }
        let width = area.width;
        let mut cells = [0u8; 512];
        let cells = &mut cells[..usize::from(width).min(512)];
        let mut mark = |dot: usize, bits: [u8; 2]| {
            if let Some(cell) = cells.get_mut(dot / 2) {
                *cell |= bits[dot % 2];
            }
        };
        let last = usize::from(width) * 2 - 1;
        for dot in 0..last {
            mark(dot, TRACK);
        }
        for cents in self.ticks() {
            mark(self.dot(cents, width), TICK);
        }
        let center = self.dot(0.0, width);
        mark(center, FULL);
        // the dots from the center to the needle, both included
        let bar = self.cents.map(|cents| {
            let needle = self.dot(cents, width);
            (needle.min(center), needle.max(center))
        });
        let ink = self.cents.map(|c| self.ink.of(c, self.tolerances));
        // in tune, the whole row lights
        let lit = self
            .cents
            .filter(|c| c.abs() <= self.tolerances.exact)
            .map(|_| self.ink.exact);
        for (i, &bits) in cells.iter().enumerate() {
            let within = |dot: usize| bar.is_some_and(|(from, to)| (from..=to).contains(&dot));
            let (glyph, fg) = match (within(2 * i), within(2 * i + 1), ink) {
                (true, true, Some(ink)) => ('█', ink),
                (true, false, Some(ink)) => ('▌', ink),
                (false, true, Some(ink)) => ('▐', ink),
                _ => (
                    char::from_u32(0x2800 + u32::from(bits)).unwrap_or(' '),
                    self.ink.grid,
                ),
            };
            let mut style = Style::new().fg(fg);
            if let Some(lit) = lit {
                style = style.bg(lit);
            }
            let x = area.x + u16::try_from(i).unwrap_or(u16::MAX);
            buf[(x, area.y)].set_char(glyph).set_style(style);
        }
    }
}

#[cfg(test)]
mod tests;
