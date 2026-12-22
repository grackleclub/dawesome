//! Monitors: the views of a tap that a node draws, each across whatever
//! area it is given, clipped when that is small.
//!
//! Only `core`, `alloc`, and ratatui's no_std widgets, so it can draw on an
//! embedded display. Samples come straight from an instrument's tee, so
//! whoever reads them maps them through `finite` before they get here.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::widgets::Widget;

use crate::view::widgets::scope::Oscilloscope;
use crate::view::widgets::spectrum::Spectrum;
use crate::view::widgets::tuner::{Reading, Tuner};

/// A sample as drawn: non-finite reads as silence.
pub(crate) fn finite(sample: f32) -> f32 {
    if sample.is_finite() {
        sample
    } else {
        0.0
    }
}

/// One monitor and what it draws.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Tiny<'a> {
    /// the wave, oldest first, already triggered, every sample finite
    Scope(&'a [f32]),
    Spectrum {
        /// per bin, DC to nyquist, every one finite
        amplitudes: &'a [f32],
        /// the quietest level drawn, in dB below full scale
        floor_db: f32,
    },
    Gain {
        level: f32,
        clipped: bool,
        /// the colour of the thin bar a level below its floor draws
        quiet: Color,
    },
    /// what the tuner heard, `None` for nothing
    Tuner(Option<Reading>),
}

/// A node's monitors, indexed by `Monitor as usize`.
pub(crate) type Tinies<'a> = [Tiny<'a>; 4];

impl Widget for Tiny<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.is_empty() {
            return;
        }
        match self {
            Tiny::Scope(wave) => Oscilloscope { wave }.render(area, buf),
            Tiny::Spectrum {
                amplitudes,
                floor_db,
            } => Spectrum {
                amplitudes,
                floor_db,
            }
            .render(area, buf),
            Tiny::Gain {
                level,
                clipped,
                quiet,
            } => Gain {
                level,
                clipped,
                quiet,
            }
            .render(area, buf),
            Tiny::Tuner(reading) => Tuner { reading }.render(area, buf),
        }
    }
}

/// A gain bar's colour: red when it clipped.
pub(crate) fn gain_style(clipped: bool) -> Style {
    let color = if clipped { Color::Red } else { Color::Green };
    Style::new().fg(color)
}

/// A level as a bar two cells wide up the middle, in eighths of a row, red
/// when it clipped. Below its floor it is a thin bar along the bottom in
/// `quiet`, so a live but silent tap still shows.
pub(crate) struct Gain {
    /// 0.0..1.0; anything else is clamped, and NaN reads as 0.0
    pub(crate) level: f32,
    pub(crate) clipped: bool,
    pub(crate) quiet: Color,
}

/// The bar's width.
const BAR: u16 = 2;

impl Widget for Gain {
    fn render(self, area: Rect, buf: &mut Buffer) {
        const BARS: [&str; 7] = ["▁", "▂", "▃", "▄", "▅", "▆", "▇"];
        if area.is_empty() {
            return;
        }
        let level = if self.level.is_nan() {
            0.0
        } else {
            self.level.clamp(0.0, 1.0)
        };
        // rounded by hand: f32::round is not in core
        let mut eighths = (level * f32::from(area.height) * 8.0 + 0.5) as usize;
        let x = area.x + area.width.saturating_sub(BAR) / 2;
        let wide = usize::from(BAR.min(area.right() - x));
        let bar = |buf: &mut Buffer, y, glyph, style| {
            for dx in 0..wide as u16 {
                buf.set_stringn(x + dx, y, glyph, 1, style);
            }
        };
        if eighths == 0 {
            bar(buf, area.bottom() - 1, BARS[0], Style::new().fg(self.quiet));
            return;
        }
        for y in (area.y..area.bottom()).rev() {
            let glyph = match eighths {
                0 => break,
                1..=7 => BARS[eighths - 1],
                _ => "█",
            };
            bar(buf, y, glyph, gain_style(self.clipped));
            eighths = eighths.saturating_sub(8);
        }
    }
}

#[cfg(test)]
mod tests;
