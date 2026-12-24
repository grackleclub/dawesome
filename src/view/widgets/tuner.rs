//! Tuner: the nearest note, its cents and Hz on one line, over a needle
//! meter of the cents; a dash and an idle meter without a pitch.
//!
//! Only `core` and ratatui's no_std widgets, so it can draw on an embedded
//! display.

use core::fmt::{self, Write};

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::widgets::Widget;

use crate::spec::Tolerances;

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

/// `A4    +1.4¢  440.4` over the meter, and the meter's cents under it when
/// there are three rows and room.
pub(crate) struct Tuner<'a> {
    pub(crate) reading: Option<Reading>,
    /// the note as the scene spells it, `F♯4`; none draws its MIDI number
    pub(crate) name: Option<&'a str>,
    pub(crate) tolerances: Tolerances,
    pub(crate) ink: Ink,
}

/// Longer than any cents and Hz: `+50.0¢  ` and an f32's Hz.
const ROOM: usize = 64;

impl Widget for Tuner<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.is_empty() {
            return;
        }
        self.line(area, buf);
        let meter = Meter {
            cents: self.reading.map(|r| r.cents),
            tolerances: self.tolerances,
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
    /// The name at the left, and at the right what fits of the cents and Hz.
    fn line(&self, area: Rect, buf: &mut Buffer) {
        let Some(reading) = self.reading else {
            buf.set_stringn(area.x, area.y, "—", 1, Style::new().fg(self.ink.none));
            return;
        };
        let style = Style::new().fg(self.ink.of(reading.cents, self.tolerances));
        let width = usize::from(area.width);
        let mut number = Text::default();
        let name = match self.name {
            Some(name) => name,
            None => {
                let _ = write!(number, "{}", reading.note);
                number.as_str()
            }
        };
        let (end, _) = buf.set_stringn(area.x, area.y, name, width, style);
        // a space after the name, before what follows it
        let room = usize::from(area.right().saturating_sub(end)).saturating_sub(1);
        let mut full = Text::default();
        let mut short = Text::default();
        // a reading never fills `ROOM`; if one did, it would draw cut
        let _ = write!(full, "{:+.1}¢  {:.1}", reading.cents, reading.hz);
        let _ = write!(short, "{:+.1}¢", reading.cents);
        let text = [full.as_str(), short.as_str()]
            .into_iter()
            .find(|text| text.chars().count() <= room);
        if let Some(text) = text {
            let x = area.right() - u16::try_from(text.chars().count()).unwrap_or(0);
            buf.set_stringn(x, area.y, text, room, style);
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
