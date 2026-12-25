//! Tuner: the nearest note and its cents, over a meter of them; a dash
//! and an idle meter without a pitch.
//!
//! Only `core` and ratatui's no_std widgets, so it can draw on an embedded
//! display.

use core::fmt::{self, Write};

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::Widget;

mod meter;

pub(crate) use meter::Meter;

/// A pitch against the nearest note of a tuning.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Reading {
    /// MIDI
    pub(crate) note: u8,
    /// from the note; about -50 to 50 in twelve tones
    pub(crate) cents: f32,
    pub(crate) hz: f32,
}

/// Cents either side of a note that read exact, near, or off; past `off`
/// is noise. Each below the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tolerances {
    pub(crate) exact: f32,
    pub(crate) near: f32,
    pub(crate) off: f32,
}

/// The meter's scale, in cents either side of the center: a short tick per
/// cent to `fine`, long ticks every `tick`, ends at `span`, each below the
/// next; at most `zoom` cells a cent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Scale {
    pub(crate) span: u16,
    pub(crate) tick: u16,
    pub(crate) fine: u16,
    pub(crate) zoom: u16,
}

/// A color per band of cents, and the meter's marks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ink {
    pub(crate) exact: Color,
    pub(crate) near: Color,
    pub(crate) off: Color,
    /// past off, and no pitch
    pub(crate) none: Color,
    pub(crate) grid: Color,
}

impl Ink {
    /// The band `cents` falls in.
    pub(crate) fn of(&self, cents: f32, tolerances: Tolerances) -> Color {
        match cents.abs() {
            c if c <= tolerances.exact => self.exact,
            c if c <= tolerances.near => self.near,
            c if c <= tolerances.off => self.off,
            _ => self.none,
        }
    }
}

/// The note's name over the meter's center, its cents at the end it is
/// off toward, and the meter under them.
pub(crate) struct Tuner<'a> {
    pub(crate) reading: Option<Reading>,
    /// the reading's note as the scene spells it, `F♯4`; none draws its
    /// MIDI number
    pub(crate) name: Option<&'a str>,
    pub(crate) tolerances: Tolerances,
    pub(crate) scale: Scale,
    /// cells the in-tune band stops short of either end
    pub(crate) pill_inset: u16,
    pub(crate) ink: Ink,
}

/// Longer than any MIDI number.
const ROOM: usize = 8;

impl Widget for Tuner<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.is_empty() {
            return;
        }
        self.line(area, buf);
        let meter = Meter {
            cents: self.reading.map(|r| r.cents),
            tolerances: self.tolerances,
            scale: self.scale,
            ink: self.ink,
        };
        let below = Rect {
            y: area.y + 1,
            height: area.height - 1,
            ..area
        };
        meter.render(below, buf);
    }
}

impl Tuner<'_> {
    /// The note centered, bold, and its cents flush with the
    /// meter's end on the side it is off, when they clear it; a dash without
    /// a pitch.
    fn line(&self, area: Rect, buf: &mut Buffer) {
        let centered = |buf: &mut Buffer, text: &str, style: Style| {
            let wide = u16::try_from(text.chars().count()).unwrap_or(u16::MAX);
            let x = area.x + area.width.saturating_sub(wide) / 2;
            buf.set_stringn(x, area.y, text, usize::from(area.width), style);
            // a name wider than the area is cut at its end
            (x, x.saturating_add(wide).min(area.right()))
        };
        let Some(reading) = self.reading else {
            centered(buf, "—", Style::new().fg(self.ink.none));
            return;
        };
        let mut number = Text::default();
        let name = self.name.unwrap_or_else(|| {
            let _ = write!(number, "{}", reading.note);
            number.as_str()
        });
        let style = Style::new().add_modifier(Modifier::BOLD);
        let (mut from, mut to) = centered(buf, name, style);
        // in tune, the note sits on a band of exact's color nearly as wide
        // as the tuner
        if reading.cents.abs() <= self.tolerances.exact {
            let lit = style.fg(self.ink.exact).add_modifier(Modifier::REVERSED);
            from = from.min(area.x.saturating_add(self.pill_inset));
            to = to.max(area.right().saturating_sub(self.pill_inset));
            for x in from..to {
                buf[(x, area.y)].set_style(lit);
            }
        }
        // whole cents, half away from zero: f32::round is not in core
        let whole = (reading.cents.abs() + 0.5) as u32;
        if whole == 0 {
            return;
        }
        let mut cents = Text::default();
        let _ = write!(cents, "{whole:>2}¢");
        let label = cents.as_str();
        let wide = u16::try_from(label.chars().count()).unwrap_or(u16::MAX);
        // flush with the meter's ends, which may stop short of the area's
        let center = area.x + Meter::center(area.width);
        let cells = meter::Fit::new(self.scale, area.width).cells();
        let x = if reading.cents < 0.0 {
            center.saturating_sub(cells)
        } else {
            (center + cells + 1).saturating_sub(wide)
        };
        if x.saturating_add(wide) < from || x > to {
            buf.set_stringn(x, area.y, label, usize::from(wide), Style::new());
        }
    }
}

struct Text {
    bytes: [u8; ROOM],
    len: usize,
}

impl Default for Text {
    fn default() -> Self {
        Self {
            bytes: [0; ROOM],
            len: 0,
        }
    }
}

impl Text {
    fn as_str(&self) -> &str {
        // only whole `&str`s are written
        core::str::from_utf8(&self.bytes[..self.len]).unwrap_or_default()
    }
}

impl Write for Text {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let end = self.len + s.len();
        let to = self.bytes.get_mut(self.len..end).ok_or(fmt::Error)?;
        to.copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
