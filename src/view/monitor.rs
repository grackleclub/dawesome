//! Monitors: the views of a tap a node draws, clipped to their area.
//!
//! Only `core`, `alloc` and ratatui's no_std widgets, so it can draw on an
//! embedded display. Callers map raw tee samples through `finite` first.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::widgets::Widget;

use crate::spec::{Ticks, Tolerances};
use crate::view::widgets::scope::Oscilloscope;
use crate::view::widgets::spectrum::Spectrum;
use crate::view::widgets::tuner::{Ink, Reading, Tuner};

/// Non-finite reads as silence.
pub(crate) fn finite(sample: f32) -> f32 {
    if sample.is_finite() {
        sample
    } else {
        0.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Tiny<'a> {
    Scope {
        /// oldest first, triggered, every sample finite
        wave: &'a [f32],
        trace: Color,
        grid: Color,
    },
    Spectrum {
        /// DC to nyquist, every one finite
        amplitudes: &'a [f32],
        /// dB below full scale
        floor_db: f32,
        bars: Color,
        /// the mark of a column below `floor_db`
        floor: Color,
    },
    Gain {
        level: f32,
        clipped: bool,
        /// the thin bar a level below its floor draws
        quiet: Color,
        ink: Color,
        /// the bar's color above `warn_at` and not clipped
        warn: Color,
        warn_at: f32,
        clip: Color,
    },
    Tuner {
        reading: Option<Reading>,
        /// the notes below, at, and above the reading's, as the scene
        /// spells them
        names: [Option<&'a str>; 3],
        tolerances: Tolerances,
        span: f32,
        knee: f32,
        pill_inset: u16,
        ticks: Ticks,
        ink: Ink,
    },
}

/// A tuner in plain colors.
#[cfg(test)]
pub(crate) const fn tuner_tiny(
    reading: Option<Reading>,
    names: [Option<&'static str>; 3],
) -> Tiny<'static> {
    Tiny::Tuner {
        reading,
        names,
        span: 50.0,
        knee: 5.0,
        pill_inset: 1,
        ticks: Ticks { major: 0, inner: 0 },
        tolerances: Tolerances {
            exact: 1.0,
            near: 5.0,
            off: 15.0,
        },
        ink: Ink {
            exact: Color::Green,
            near: Color::Blue,
            off: Color::Yellow,
            none: Color::Gray,
            grid: Color::DarkGray,
        },
    }
}

/// By `Monitor as usize`.
pub(crate) type Tinies<'a> = [Tiny<'a>; 4];

impl Widget for Tiny<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.is_empty() {
            return;
        }
        match self {
            Tiny::Scope { wave, trace, grid } => {
                Oscilloscope { wave, trace, grid }.render(area, buf)
            }
            Tiny::Spectrum {
                amplitudes,
                floor_db,
                bars,
                floor,
            } => Spectrum {
                amplitudes,
                floor_db,
                bars,
                floor,
            }
            .render(area, buf),
            Tiny::Gain {
                level,
                clipped,
                quiet,
                ink,
                warn,
                warn_at,
                clip,
            } => Gain {
                level,
                clipped,
                quiet,
                ink,
                warn,
                warn_at,
                clip,
            }
            .render(area, buf),
            Tiny::Tuner {
                reading,
                names,
                tolerances,
                span,
                knee,
                pill_inset,
                ticks,
                ink,
            } => Tuner {
                reading,
                names,
                tolerances,
                span,
                knee,
                pill_inset,
                ticks,
                ink,
            }
            .render(area, buf),
        }
    }
}

/// A level as a bar in eighths of a row. Below its floor a thin bar in
/// `quiet` shows that a silent tap is live.
pub(crate) struct Gain {
    /// 0.0..1.0; clamped, and NaN reads as 0.0
    pub(crate) level: f32,
    pub(crate) clipped: bool,
    pub(crate) quiet: Color,
    pub(crate) ink: Color,
    /// the bar's color above `warn_at`, on the same scale as `level`
    pub(crate) warn: Color,
    pub(crate) warn_at: f32,
    /// the bar's color while clipped
    pub(crate) clip: Color,
}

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
        // by hand: f32::round is not in core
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
        let ink = if self.clipped {
            self.clip
        } else if level > self.warn_at {
            self.warn
        } else {
            self.ink
        };
        for y in (area.y..area.bottom()).rev() {
            let glyph = match eighths {
                0 => break,
                1..=7 => BARS[eighths - 1],
                _ => "█",
            };
            bar(buf, y, glyph, Style::new().fg(ink));
            eighths = eighths.saturating_sub(8);
        }
    }
}

#[cfg(test)]
mod tests;
