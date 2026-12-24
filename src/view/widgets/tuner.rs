//! Tuner: the nearest note between its neighbors, over a needle meter of
//! its cents; a dash and an idle meter without a pitch.
//!
//! Only `core` and ratatui's no_std widgets, so it can draw on an embedded
//! display.

use core::fmt::{self, Write};

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::Widget;

use crate::spec::{Scale, Tolerances};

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

/// The note's name over the meter's center, its neighbors' at the meter's
/// ends, and the needle under them.
pub(crate) struct Tuner<'a> {
    pub(crate) reading: Option<Reading>,
    /// the notes below, at, and above the reading's, as the scene spells
    /// them, `F♯4`; none draws a note's MIDI number
    pub(crate) names: [Option<&'a str>; 3],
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
    /// The note centered, in its band's color, and its neighbors flush with
    /// the ends when they clear it; a dash without a pitch.
    fn line(&self, area: Rect, buf: &mut Buffer) {
        let centered = |buf: &mut Buffer, text: &str, style: Style| {
            let wide = u16::try_from(text.chars().count()).unwrap_or(u16::MAX);
            let x = area.x + area.width.saturating_sub(wide) / 2;
            buf.set_stringn(x, area.y, text, usize::from(area.width), style);
            (x, x.saturating_add(wide))
        };
        let Some(reading) = self.reading else {
            centered(buf, "—", Style::new().fg(self.ink.none));
            return;
        };
        let mut numbers = [Text::default(), Text::default(), Text::default()];
        let notes = [
            reading.note.checked_sub(1),
            Some(reading.note),
            reading.note.checked_add(1).filter(|&n| n < 128),
        ];
        let mut names: [Option<&str>; 3] = [None; 3];
        for ((name, number), (given, note)) in names
            .iter_mut()
            .zip(numbers.iter_mut())
            .zip(self.names.iter().zip(notes))
        {
            *name = match (given, note) {
                (Some(given), _) => Some(given),
                (None, Some(note)) => {
                    let _ = write!(number, "{note}");
                    Some(number.as_str())
                }
                (None, None) => None,
            };
        }
        let style = Style::new()
            .fg(self.ink.of(reading.cents, self.tolerances))
            .add_modifier(Modifier::BOLD);
        let (mut from, mut to) = centered(buf, names[1].unwrap_or_default(), style);
        // in tune, the note sits on a band of its color nearly as wide as
        // the tuner
        if reading.cents.abs() <= self.tolerances.exact {
            let lit = style.add_modifier(Modifier::REVERSED);
            from = from.min(area.x.saturating_add(self.pill_inset));
            to = to.max(area.right().saturating_sub(self.pill_inset));
            for x in from..to {
                buf[(x, area.y)].set_style(lit);
            }
        }
        let grid = Style::new().fg(self.ink.grid);
        // flush with the meter's ends, which may stop short of the area's
        let center = area.x + Meter::center(area.width);
        let cells = meter::Fit::new(self.scale, area.width).cells();
        let (left, right) = (center - cells, center + cells + 1);
        if let Some(below) = names[0] {
            let wide = u16::try_from(below.chars().count()).unwrap_or(u16::MAX);
            if left.saturating_add(wide) < from {
                buf.set_stringn(left, area.y, below, usize::from(wide), grid);
            }
        }
        if let Some(above) = names[2] {
            let wide = u16::try_from(above.chars().count()).unwrap_or(u16::MAX);
            let x = right.saturating_sub(wide);
            if x > to {
                buf.set_stringn(x, area.y, above, usize::from(wide), grid);
            }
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
