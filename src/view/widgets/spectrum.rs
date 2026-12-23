//! Spectrum: amplitude per bin as bars on a log frequency axis.
//!
//! Only `core`, `alloc` and ratatui's no_std widgets, so it can draw on an
//! embedded display; the transform stays with the runtime.

use alloc::vec::Vec;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::widgets::{Sparkline, Widget};

/// Absolute, so a given height is always the same level.
const STEPS: u64 = 100;

/// Amplitude per bin, DC to nyquist.
pub(crate) struct Spectrum<'a> {
    pub(crate) amplitudes: &'a [f32],
    /// dB below full scale
    pub(crate) floor_db: f32,
    pub(crate) bars: Color,
    /// the thin mark a column below `floor_db` draws on the bottom row
    pub(crate) floor: Color,
}

impl Widget for Spectrum<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let heights: Vec<u64> = columns(self.amplitudes, usize::from(area.width), self.floor_db)
            .into_iter()
            .map(|column| (column * STEPS as f32 + 0.5) as u64)
            .collect();
        Sparkline::default()
            .data(heights.iter().copied())
            .max(STEPS)
            .style(Style::new().fg(self.bars))
            .render(area, buf);
        if area.height == 0 {
            return;
        }
        let bottom = area.bottom() - 1;
        let floor = Style::new().fg(self.floor);
        for (x, _) in (area.x..area.right())
            .zip(&heights)
            .filter(|(_, h)| **h == 0)
        {
            buf[(x, bottom)].set_symbol("▁").set_style(floor);
        }
    }
}

/// Each column the loudest bin it covers, on a dB scale from 0.0 to 1.0.
/// The axis starts at one bin, not DC, so every column is a frequency the
/// transform can resolve.
fn columns(amplitudes: &[f32], width: usize, floor_db: f32) -> Vec<f32> {
    let nyquist = amplitudes.len().saturating_sub(1);
    if nyquist == 0 {
        return alloc::vec![0.0; width];
    }
    let octaves = log2(nyquist as f32);
    let edge = |at: f32| exp2(octaves * at / width as f32);
    (0..width)
        .map(|column| {
            let first = ceil(edge(column as f32)) as usize;
            // no edge passes nyquist
            let last = if column + 1 == width {
                nyquist
            } else {
                (ceil(edge(column as f32 + 1.0)) as usize).saturating_sub(1)
            };
            // a column narrower than a bin repeats the nearest one
            let loudest = if first <= last {
                amplitudes[first..=last].iter().copied().fold(0.0, f32::max)
            } else {
                amplitudes[(edge(column as f32 + 0.5) + 0.5) as usize]
            };
            scale(loudest, floor_db)
        })
        .collect()
}

/// `floor_db`, below 0, at the bottom; full scale at the top.
fn scale(amplitude: f32, floor_db: f32) -> f32 {
    if amplitude < f32::MIN_POSITIVE {
        return 0.0;
    }
    let db = 20.0 * core::f32::consts::LOG10_2 * log2(amplitude);
    ((db - floor_db) / -floor_db).clamp(0.0, 1.0)
}

// `core` lacks these. Copies of the crate's `approx`, so the widget names
// nothing of the crate; its tests pin them to `std`.

/// Saturates past ±126.
fn exp2(x: f32) -> f32 {
    use core::f32::consts::LN_2;
    const C2: f32 = LN_2 * LN_2 / 2.0;
    const C3: f32 = C2 * LN_2 / 3.0;
    const C4: f32 = C3 * LN_2 / 4.0;
    const C5: f32 = C4 * LN_2 / 5.0;
    let x = x.clamp(-126.0, 126.0);
    let mut whole = x as i32;
    if whole as f32 > x {
        whole -= 1;
    }
    let f = x - whole as f32;
    let frac = 1.0 + f * (LN_2 + f * (C2 + f * (C3 + f * (C4 + f * C5))));
    frac * f32::from_bits(((whole + 127) as u32) << 23)
}

/// For a normal, positive `x`.
fn log2(x: f32) -> f32 {
    let bits = x.to_bits();
    let exponent = ((bits >> 23) & 0xff) as i32 - 127;
    let m = f32::from_bits((bits & 0x007f_ffff) | 0x3f80_0000);
    let s = (m - 1.0) / (m + 1.0);
    let s2 = s * s;
    let atanh = s * (1.0 + s2 * (1.0 / 3.0 + s2 * (1.0 / 5.0 + s2 * (1.0 / 7.0 + s2 / 9.0))));
    exponent as f32 + 2.0 * atanh * core::f32::consts::LOG2_E
}

/// For `x` within `i32`'s range.
fn ceil(x: f32) -> f32 {
    let whole = x as i32 as f32;
    if whole < x {
        whole + 1.0
    } else {
        whole
    }
}

#[cfg(test)]
mod tests;
