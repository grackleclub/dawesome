//! The tuner's gauge: a bar from a center dot toward the reading's cents,
//! on a ticked track. The `fine` cents nearest the note take a cell or
//! more each; past them, each long tick's step takes as many cells as the
//! width allows. In tune, the dot fills.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Widget;

use super::Ink;
use crate::spec::{Scale, Tolerances};

/// A bar from the center toward the reading on one row. Off pitch, the
/// center is a dot cut from a cell of the band's color, so a reading too
/// small for a half cell shows; in tune, the dot itself is green.
pub(crate) struct Meter {
    pub(crate) cents: Option<f32>,
    pub(crate) tolerances: Tolerances,
    pub(crate) scale: Scale,
    pub(crate) ink: Ink,
}

/// A long tick, across the track, and a short one, above it.
const MAJOR: char = '┼';
const MINOR: char = '┴';

/// How one side of the meter spends its cells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Fit {
    /// `per` cells a fine cent, `first` cells on to the first long tick,
    /// then `step` cells per long tick; `cells` in all.
    Ticked {
        per: u16,
        first: u16,
        step: u16,
        cells: u16,
    },
    /// Too narrow for ticks: `cells` cells, even over the span.
    Even { cells: u16 },
}

impl Fit {
    /// The most cells a fine cent that fits a meter `width` cells wide,
    /// with at least as many cells a long tick, then the widest long
    /// ticks.
    pub(crate) fn new(scale: Scale, width: u16) -> Self {
        let side = Meter::center(width);
        let Scale {
            span,
            tick,
            fine,
            zoom,
        } = scale;
        for per in (1..=zoom.max(1)).rev() {
            // far cents never wider than fine ones
            for step in (per..=per * tick).rev() {
                let first = (step * (tick - fine)).div_ceil(tick).max(1);
                let cells = per * fine + first + (step * (span - tick)).div_ceil(tick);
                if cells <= side {
                    return Fit::Ticked {
                        per,
                        first,
                        step,
                        cells,
                    };
                }
            }
        }
        Fit::Even { cells: side }
    }

    pub(crate) fn cells(self) -> u16 {
        match self {
            Fit::Ticked { cells, .. } | Fit::Even { cells } => cells,
        }
    }

    /// Cells from the center for `cents`, unsigned, at most the side's.
    fn at(self, scale: Scale, cents: f32) -> f32 {
        let span = f32::from(scale.span);
        let c = if cents.abs() < span {
            cents.abs()
        } else {
            span
        };
        let (tick, fine) = (f32::from(scale.tick), f32::from(scale.fine));
        match self {
            Fit::Even { cells } => c / span * f32::from(cells),
            Fit::Ticked { per, .. } if c <= fine => c * f32::from(per),
            Fit::Ticked { per, first, .. } if c <= tick => {
                fine * f32::from(per) + f32::from(first) * (c - fine) / (tick - fine)
            }
            Fit::Ticked {
                per, first, step, ..
            } => fine * f32::from(per) + f32::from(first) + f32::from(step) * (c - tick) / tick,
        }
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
        let halves = Fit::new(self.scale, width).at(self.scale, cents) * 2.0;
        // half away from zero by hand, so either side mirrors: f32::round
        // is not in core
        let far = (halves + 0.5) as i32;
        if cents < 0.0 {
            -far
        } else {
            far
        }
    }

    /// The tick on the track's cell `away` from the center, if any.
    fn tick(&self, fit: Fit, away: u16) -> Option<char> {
        let Fit::Ticked {
            per,
            first,
            step,
            cells,
        } = fit
        else {
            return None;
        };
        let Scale {
            span, tick, fine, ..
        } = self.scale;
        if away <= per * fine {
            return away.is_multiple_of(per).then_some(MINOR);
        }
        // the span's end, when no long tick falls on it
        if away == cells {
            return Some(MAJOR);
        }
        let past = away.checked_sub(per * fine + first)?;
        (past.is_multiple_of(step) && tick + past / step * tick <= span).then_some(MAJOR)
    }
}

impl Widget for Meter {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.is_empty() {
            return;
        }
        let center = Self::center(area.width);
        let fit = Fit::new(self.scale, area.width);
        let reach = self.cents.map_or(0, |c| self.reach(c, area.width));
        let ink = self.cents.map(|c| self.ink.of(c, self.tolerances));
        let exact = self.cents.is_some_and(|c| c.abs() <= self.tolerances.exact);
        let grid = Style::new().fg(self.ink.grid);
        for i in 0..area.width {
            // the cell's place from the center; its half cells, the nearer
            // first
            let away = i32::from(i) - i32::from(center);
            let far = u16::try_from(away.unsigned_abs()).unwrap_or(u16::MAX);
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
                _ if far > fit.cells() => (' ', grid),
                _ => (self.tick(fit, far).unwrap_or('─'), grid),
            };
            buf[(area.x + i, area.y)].set_char(glyph).set_style(style);
        }
    }
}

#[cfg(test)]
mod tests;
