//! Monitors: the views of a tap that a node draws, each across whatever
//! area it is given, clipped when that is small.
//!
//! Only `core`, `alloc`, and ratatui's no_std widgets, so it can draw on an
//! embedded display. Samples come straight from an instrument's tee, so
//! non-finite ones are read as silence.

use alloc::vec::Vec;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::widgets::Widget;

use crate::tree::Monitor;
use crate::view::scope::Oscilloscope;
use crate::view::spectrum::Spectrum;

/// A sample as drawn: non-finite reads as silence.
pub(crate) fn finite(sample: f32) -> f32 {
    if sample.is_finite() {
        sample
    } else {
        0.0
    }
}

/// One monitor, with every input it might need; it reads only its own.
pub(crate) struct Tiny<'a> {
    pub(crate) monitor: Monitor,
    /// oldest first, already triggered
    pub(crate) wave: &'a [f32],
    /// per bin, DC to nyquist
    pub(crate) amplitudes: &'a [f32],
    pub(crate) level: f32,
    pub(crate) clipped: bool,
    /// the note, then its Hz, apart; drawn on one line, right-aligned
    pub(crate) reading: Option<&'a str>,
    /// the quietest level the spectrum draws, in dB below full scale
    pub(crate) floor_db: f32,
    /// the colour of the thin bar a gain below its floor draws
    pub(crate) quiet: Color,
}

impl Widget for Tiny<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.is_empty() {
            return;
        }
        match self.monitor {
            Monitor::Oscilloscope => {
                let wave: Vec<f32> = self.wave.iter().copied().map(finite).collect();
                Oscilloscope { wave: &wave }.render(area, buf);
            }
            Monitor::Spectrograph => {
                let amplitudes: Vec<f32> = self.amplitudes.iter().copied().map(finite).collect();
                Spectrum {
                    amplitudes: &amplitudes,
                    floor_db: self.floor_db,
                }
                .render(area, buf);
            }
            Monitor::Gain => Gain {
                level: self.level,
                clipped: self.clipped,
                quiet: self.quiet,
            }
            .render(area, buf),
            Monitor::Tuner => {
                let words: Vec<&str> = self.reading.unwrap_or("—").split_whitespace().collect();
                let reading = words.join("  ");
                let pad = usize::from(area.width).saturating_sub(reading.chars().count());
                let x = area.x + u16::try_from(pad).unwrap_or(0);
                buf.set_stringn(
                    x,
                    area.y,
                    reading,
                    usize::from(area.right() - x),
                    Style::new(),
                );
            }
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
        if eighths == 0 {
            let floor = BARS[0].repeat(wide);
            buf.set_stringn(
                x,
                area.bottom() - 1,
                floor,
                wide,
                Style::new().fg(self.quiet),
            );
            return;
        }
        for y in (area.y..area.bottom()).rev() {
            let bar = match eighths {
                0 => break,
                1..=7 => BARS[eighths - 1],
                _ => "█",
            };
            buf.set_stringn(x, y, bar.repeat(wide), wide, gain_style(self.clipped));
            eighths = eighths.saturating_sub(8);
        }
    }
}

#[cfg(test)]
mod tests;
