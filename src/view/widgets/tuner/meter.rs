//! The tuner's needle: cents across a braille track, even near the note
//! and logarithmic out to half a semitone.

use core::fmt::Write;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

use super::{Ink, Text};
use crate::approx;
use crate::spec::Tolerances;

/// Cents at either end; a reading past them clamps.
const SPAN: f32 = 50.0;
/// Width at which the cents of each tick fit under it.
const LABELED: u16 = 30;

/// Dots of one braille column: the left, then the right.
const FULL: [u8; 2] = [0x47, 0xB8];
const TICK: [u8; 2] = [0x44, 0xA0];
const TRACK: [u8; 2] = [0x40, 0x80];

/// The needle on its first row, and the ticks' cents on a second when
/// there is room.
pub(crate) struct Meter {
    pub(crate) cents: Option<f32>,
    pub(crate) tolerances: Tolerances,
    pub(crate) ink: Ink,
}

/// Where `cents` sits from the center, -1 to 1: even within `knee` cents,
/// then logarithmic to the ends.
pub(crate) fn scale(cents: f32, knee: f32) -> f32 {
    let far = if cents.abs() < SPAN {
        cents.abs()
    } else {
        SPAN
    };
    let at = approx::log2(1.0 + far / knee) / approx::log2(1.0 + SPAN / knee);
    if cents < 0.0 {
        -at
    } else {
        at
    }
}

impl Meter {
    /// The ticks' cents, left to right.
    fn ticks(&self) -> [f32; 7] {
        let Tolerances { near, off, .. } = self.tolerances;
        [-SPAN, -off, -near, 0.0, near, off, SPAN]
    }

    /// The dot `cents` falls on: an odd count of them, so 0 has a center.
    fn dot(&self, cents: f32, width: u16) -> usize {
        let center = f32::from(width) - 1.0;
        // half away from zero by hand: f32::round is not in core
        let at = center + scale(cents, self.tolerances.near) * center + 0.5;
        at as usize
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
        mark(self.dot(0.0, width), FULL);
        let needle = self.cents.map(|cents| self.dot(cents, width));
        if let Some(dot) = needle {
            mark(dot, FULL);
        }
        let ink = self.cents.map(|c| self.ink.of(c, self.tolerances));
        for (x, &bits) in (area.x..).zip(cells.iter()) {
            let glyph = char::from_u32(0x2800 + u32::from(bits)).unwrap_or(' ');
            let color = match (needle, ink) {
                (Some(dot), Some(ink)) if usize::from(x - area.x) == dot / 2 => ink,
                _ => self.ink.grid,
            };
            buf[(x, area.y)]
                .set_char(glyph)
                .set_style(Style::new().fg(color));
        }
        if area.height > 1 && width >= LABELED {
            self.label(
                Rect {
                    y: area.y + 1,
                    height: 1,
                    ..area
                },
                buf,
            );
        }
    }
}

impl Meter {
    /// Each tick's cents under it, the ends flush with the meter's; one
    /// that would touch the last drawn is left out.
    fn label(&self, row: Rect, buf: &mut Buffer) {
        let style = Style::new().fg(self.ink.grid);
        let mut free = row.x;
        let ticks = self.ticks();
        for (i, cents) in ticks.into_iter().enumerate() {
            let mut text = Text::default();
            let _ = match cents == 0.0 {
                true => text.write_str("0"),
                false => write!(text, "{cents:+}"),
            };
            let text = text.as_str();
            let wide = u16::try_from(text.chars().count()).unwrap_or(u16::MAX);
            let at = row.x + u16::try_from(self.dot(cents, row.width) / 2).unwrap_or(0);
            let x = match i {
                0 => row.x,
                _ if i == ticks.len() - 1 => row.right().saturating_sub(wide),
                _ => at.saturating_sub(wide / 2),
            };
            if x < free || x + wide > row.right() {
                continue;
            }
            buf.set_stringn(x, row.y, text, usize::from(wide), style);
            free = x + wide + 1;
        }
    }
}

#[cfg(test)]
mod tests;
