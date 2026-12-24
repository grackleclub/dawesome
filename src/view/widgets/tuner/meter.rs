//! The tuner's gauge: a heavy bar from a center mark toward the reading's
//! cents, on a thin track from the note below to the note above, even
//! throughout or logarithmic past a knee.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

use super::Ink;
use crate::approx;
use crate::spec::Tolerances;

/// Cents at either end, a semitone; a reading past them clamps.
pub(crate) const SPAN: f32 = 100.0;

/// A bar from the center toward the reading on one row; the center takes
/// the band's color too, so a reading too small for a half cell shows.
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
    /// The center cell; as many cells lie left of it as right, but for an
    /// even width's one spare at the right.
    pub(crate) fn center(width: u16) -> u16 {
        width.saturating_sub(1) / 2
    }

    /// Half cells from the center the bar reaches, signed: as many either
    /// side for the same cents.
    pub(crate) fn reach(&self, cents: f32, width: u16) -> i32 {
        let halves = f32::from(Self::center(width)) * 2.0;
        let from = scale(cents, self.knee) * halves;
        // half away from zero by hand, so either side mirrors: f32::round
        // is not in core
        let far = (from.abs() + 0.5) as i32;
        if from < 0.0 {
            -far
        } else {
            far
        }
    }
}

impl Widget for Meter {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.is_empty() {
            return;
        }
        let center = Self::center(area.width);
        let reach = self.cents.map_or(0, |c| self.reach(c, area.width));
        let ink = self.cents.map(|c| self.ink.of(c, self.tolerances));
        for i in 0..area.width {
            // half cells this cell covers, the nearer first
            let away = i32::from(i) - i32::from(center);
            let glyph = match (away, reach) {
                (0, _) => '┼',
                (a, r) if a > 0 && r >= 2 * a => '━',
                (a, r) if a > 0 && r == 2 * a - 1 => '╸',
                (a, r) if a < 0 && r <= 2 * a => '━',
                (a, r) if a < 0 && r == 2 * a + 1 => '╺',
                _ => '─',
            };
            let fg = match (glyph, ink) {
                ('─', _) | (_, None) => self.ink.grid,
                (_, Some(ink)) => ink,
            };
            buf[(area.x + i, area.y)]
                .set_char(glyph)
                .set_style(Style::new().fg(fg));
        }
    }
}

#[cfg(test)]
mod tests;
