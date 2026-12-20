//! Tiny monitors: the small views of a tap that sit beside a tree node.
//!
//! Each draws when its area meets its configured minimum and collapses to
//! its letter otherwise.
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

/// The quietest level a tiny spectrum draws, in dB below full scale.
const SPECTRUM_FLOOR_DB: f32 = -60.0;

/// Whether `area` meets `monitor`'s floor of width and height.
pub(crate) fn fits(monitor: Monitor, area: Rect, floors: &[(u16, u16); 4]) -> bool {
    let (width, height) = floors[monitor as usize];
    area.width >= width && area.height >= height
}

/// The letter a monitor collapses to.
pub(crate) fn letter(monitor: Monitor) -> &'static str {
    match monitor {
        Monitor::Scope => "o",
        Monitor::Spectrum => "s",
        Monitor::Gain => "g",
        Monitor::Tuner => "t",
    }
}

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
    pub(crate) reading: Option<&'a str>,
    pub(crate) floors: &'a [(u16, u16); 4],
}

impl Widget for Tiny<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.is_empty() {
            return;
        }
        if !fits(self.monitor, area, self.floors) {
            buf.set_stringn(area.x, area.y, letter(self.monitor), 1, Style::default());
            return;
        }
        match self.monitor {
            Monitor::Scope => {
                let wave: Vec<f32> = self.wave.iter().copied().map(finite).collect();
                Oscilloscope { wave: &wave }.render(area, buf);
            }
            Monitor::Spectrum => {
                let amplitudes: Vec<f32> = self.amplitudes.iter().copied().map(finite).collect();
                Spectrum {
                    amplitudes: &amplitudes,
                    // the bins are unlabelled here, so only their ratio matters
                    size: amplitudes.len().saturating_sub(1) * 2,
                    sample_rate: 1.0,
                    floor_db: SPECTRUM_FLOOR_DB,
                }
                .render(area, buf);
            }
            Monitor::Gain => Gain {
                level: self.level,
                clipped: self.clipped,
            }
            .render(area, buf),
            Monitor::Tuner => {
                let text = self.reading.unwrap_or("—");
                buf.set_stringn(
                    area.x,
                    area.y,
                    text,
                    usize::from(area.width),
                    Style::default(),
                );
            }
        }
    }
}

/// A level as one of `▁` to `█`: 0.0..1.0, anything else clamped, and
/// NaN as 0.0.
pub(crate) fn gain_bar(level: f32) -> &'static str {
    const BARS: [&str; 8] = ["▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];
    let level = if level.is_nan() {
        0.0
    } else {
        level.clamp(0.0, 1.0)
    };
    // rounded by hand: f32::round is not in core
    BARS[(level * (BARS.len() - 1) as f32 + 0.5) as usize]
}

/// A gain bar's colour: red when it clipped.
pub(crate) fn gain_style(clipped: bool) -> Style {
    let color = if clipped { Color::Red } else { Color::Green };
    Style::new().fg(color)
}

/// A level as one cell, `▁` to `█`, red when it clipped.
pub(crate) struct Gain {
    /// 0.0..1.0; anything else is clamped, and NaN reads as 0.0
    pub(crate) level: f32,
    pub(crate) clipped: bool,
}

impl Widget for Gain {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.is_empty() {
            return;
        }
        let (bar, style) = (gain_bar(self.level), gain_style(self.clipped));
        buf.set_stringn(area.x, area.y, bar, 1, style);
    }
}

#[cfg(test)]
mod tests;
