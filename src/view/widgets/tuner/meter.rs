//! The tuner's gauge: a bar from a center dot toward the reading's cents, on
//! a thin ticked track, even throughout or logarithmic past a knee. In
//! tune, the dot fills.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Widget;

use super::Ink;
use crate::approx;
use crate::spec::{Ticks, Tolerances};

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
    pub(crate) ticks: Ticks,
    pub(crate) ink: Ink,
}

/// A long tick, across the track, and a short one, above it.
const MAJOR: &str = "┼";
const MINOR: &str = "┴";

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
                (0, None, _) => ('○', Style::new().fg(self.ink.near)),
                (0, Some(_), _) if exact => ('●', Style::new().fg(self.ink.exact)),
                // the dot in the background's color, its cell in the band's
                (0, Some(ink), _) => ('●', Style::new().fg(ink).add_modifier(Modifier::REVERSED)),
                (_, Some(ink), Some(bar)) => (bar, Style::new().fg(ink)),
                _ => ('─', Style::new().fg(self.ink.grid)),
            };
            buf[(area.x + i, area.y)].set_char(glyph).set_style(style);
        }
        if self.ticks.inner > 0 {
            self.tick(area, buf, self.ticks.inner, MINOR);
        }
        let mut cents = self.ticks.major;
        while cents > 0 && f32::from(cents) <= self.span {
            self.tick(area, buf, cents, MAJOR);
            cents = cents.saturating_add(self.ticks.major);
        }
    }
}

impl Meter {
    /// A tick `cents` either side, on the track only: the bar and the
    /// center cover it.
    fn tick(&self, area: Rect, buf: &mut Buffer, cents: u16, glyph: &str) {
        if f32::from(cents) > self.span {
            return;
        }
        let center = i32::from(Self::center(area.width));
        // the cell holding the tick's half cell
        let away = (self.reach(f32::from(cents), area.width) + 1) / 2;
        for x in [center - away, center + away] {
            let Ok(x) = u16::try_from(x) else { continue };
            if away == 0 || x >= area.width {
                continue;
            }
            let cell = &mut buf[(area.x + x, area.y)];
            if matches!(cell.symbol(), "─" | MINOR) {
                cell.set_symbol(glyph);
            }
        }
    }
}

#[cfg(test)]
mod tests;
