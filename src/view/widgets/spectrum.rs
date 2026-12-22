//! Spectrum: amplitude per bin, drawn as bars on a log frequency axis from
//! one bin to nyquist.
//!
//! Only `core`, `alloc`, and ratatui's no_std widgets, so it can draw on an
//! embedded display. The transform that makes the bins stays with the
//! runtime, so an embedded build can swap it without touching this.

use alloc::vec::Vec;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::widgets::{Sparkline, Widget};

/// Bar heights: fine enough that a bar moves smoothly, and absolute, so a
/// given height is always the same level.
const STEPS: u64 = 100;

/// Amplitude per bin, DC to nyquist, drawn one bar per column.
pub(crate) struct Spectrum<'a> {
    pub(crate) amplitudes: &'a [f32],
    /// the quietest level drawn, in dB below full scale
    pub(crate) floor_db: f32,
}

impl Widget for Spectrum<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let columns = columns(self.amplitudes, usize::from(area.width), self.floor_db);
        Sparkline::default()
            .data(
                columns
                    .into_iter()
                    .map(|column| (column * STEPS as f32 + 0.5) as u64),
            )
            .max(STEPS)
            .style(Style::new().fg(Color::Cyan))
            .render(area, buf);
    }
}

/// `width` columns on a log frequency axis from one bin up to nyquist,
/// each the loudest bin it covers as a 0.0..1.0 position on a dB scale.
/// Starting at one bin rather than DC keeps every column a frequency the
/// transform can resolve.
fn columns(amplitudes: &[f32], width: usize, floor_db: f32) -> Vec<f32> {
    let nyquist = amplitudes.len().saturating_sub(1);
    if nyquist == 0 {
        return alloc::vec![0.0; width];
    }
    let octaves = log2(nyquist as f32);
    // column edges in bins: 1 at the left, nyquist at the right
    let edge = |at: f32| exp2(octaves * at / width as f32);
    (0..width)
        .map(|column| {
            let first = ceil(edge(column as f32)) as usize;
            // the last column takes nyquist, which no edge passes
            let last = if column + 1 == width {
                nyquist
            } else {
                (ceil(edge(column as f32 + 1.0)) as usize).saturating_sub(1)
            };
            // low columns are narrower than a bin, so they repeat the
            // bin nearest their centre
            let loudest = if first <= last {
                amplitudes[first..=last].iter().copied().fold(0.0, f32::max)
            } else {
                amplitudes[(edge(column as f32 + 0.5) + 0.5) as usize]
            };
            scale(loudest, floor_db)
        })
        .collect()
}

/// Amplitude to a 0.0..1.0 position, with `floor_db` (below 0) at the
/// bottom and full scale at the top.
fn scale(amplitude: f32, floor_db: f32) -> f32 {
    if amplitude < f32::MIN_POSITIVE {
        return 0.0;
    }
    let db = 20.0 * core::f32::consts::LOG10_2 * log2(amplitude);
    ((db - floor_db) / -floor_db).clamp(0.0, 1.0)
}

// `core` lacks these float functions. Copies of the crate's `approx`, so
// the widget names nothing of the crate; its tests pin them to `std`.

/// `2^x`, saturating past ±126.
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

/// `log2(x)` for a normal, positive `x`.
fn log2(x: f32) -> f32 {
    let bits = x.to_bits();
    let exponent = ((bits >> 23) & 0xff) as i32 - 127;
    let m = f32::from_bits((bits & 0x007f_ffff) | 0x3f80_0000);
    let s = (m - 1.0) / (m + 1.0);
    let s2 = s * s;
    let atanh = s * (1.0 + s2 * (1.0 / 3.0 + s2 * (1.0 / 5.0 + s2 * (1.0 / 7.0 + s2 / 9.0))));
    exponent as f32 + 2.0 * atanh * core::f32::consts::LOG2_E
}

/// `ceil(x)` for `x` within `i32`'s range.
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
