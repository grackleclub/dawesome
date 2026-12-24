//! The tuner's gauge: a bar from a center dot toward the reading's cents, on
//! a thin track from the note below to the note above, even throughout or
//! logarithmic past a knee. In tune, the dot fills.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Widget;

use super::Ink;
use crate::approx;
use crate::spec::Tolerances;

/// A bar from the center toward the reading on one row. Off pitch, the
/// center is a dot cut from a cell of the band's color, so a reading too
/// small for a half cell shows; in tune, the dot itself is green.
pub(crate) struct Meter {
    pub(crate) cents: Option<f32>,
    pub(crate) tolerances: Tolerances,
    /// cents at either end; a reading past them clamps
    pub(crate) span: f32,
    /// cents within which the scale is even, logarithmic past them; 0 is
    /// even throughout
    pub(crate) knee: f32,
    pub(crate) ink: Ink,
}

/// Where `cents` sits from the center, -1 to 1 at `span`: even within
/// `knee` cents, then logarithmic to the ends; a `knee` of 0 is even
/// throughout.
pub(crate) fn scale(cents: f32, span: f32, knee: f32) -> f32 {
    let far = if cents.abs() < span {
        cents.abs()
    } else {
        span
    };
    let at = if knee > 0.0 {
        approx::log2(1.0 + far / knee) / approx::log2(1.0 + span / knee)
    } else {
        far / span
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
        let from = scale(cents, self.span, self.knee) * halves;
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
        let exact = self.cents.is_some_and(|c| c.abs() <= self.tolerances.exact);
        for i in 0..area.width {
            // the cell's place from the center; its half cells, the nearer
            // first
            let away = i32::from(i) - i32::from(center);
            let bar = match (away, reach) {
                (a, r) if a > 0 && r >= 2 * a => Some('█'),
                (a, r) if a > 0 && r == 2 * a - 1 => Some('▌'),
                (a, r) if a < 0 && r <= 2 * a => Some('█'),
                (a, r) if a < 0 && r == 2 * a + 1 => Some('▐'),
                _ => None,
            };
            let (glyph, style) = match (away, ink, bar) {
                (0, None, _) => ('○', Style::new().fg(self.ink.grid)),
                (0, Some(_), _) if exact => ('●', Style::new().fg(self.ink.exact)),
                // the dot in the background's color, its cell in the band's
                (0, Some(ink), _) => ('●', Style::new().fg(ink).add_modifier(Modifier::REVERSED)),
                (_, Some(ink), Some(bar)) => (bar, Style::new().fg(ink)),
                _ => ('─', Style::new().fg(self.ink.grid)),
            };
            buf[(area.x + i, area.y)].set_char(glyph).set_style(style);
        }
    }
}

#[cfg(test)]
mod tests;
