//! Tuner: a pitch reading on one line, right-aligned, or a dash when there
//! is none.
//!
//! Only `core` and ratatui's no_std widgets, so it can draw on an embedded
//! display. Detecting the pitch stays with the runtime.

use core::fmt::{self, Write};

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

/// A pitch against A440 in twelve-tone equal temperament.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Reading {
    /// the nearest note's letter and any sharp, `C#`
    pub(crate) note: &'static str,
    pub(crate) octave: i32,
    /// from the nearest note, -50 to 50
    pub(crate) cents: i32,
    pub(crate) hz: f32,
}

/// `reading` as `A4+3  440.0`: the note, its octave and signed cents, then
/// two spaces and its Hz; `—` for none. Drawn on the area's top row, its
/// right end at the area's, cut at the right when the row is narrower.
pub(crate) struct Tuner {
    pub(crate) reading: Option<Reading>,
}

/// Longer than any reading: `C#-2147483648-50  ` and an f32's Hz.
const ROOM: usize = 64;

impl Widget for Tuner {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.is_empty() {
            return;
        }
        let mut text = Text::default();
        // a reading never fills `ROOM`; if one did, it would draw cut
        let _ = match self.reading {
            Some(r) => write!(text, "{}{}{:+}  {:.1}", r.note, r.octave, r.cents, r.hz),
            None => text.write_str("—"),
        };
        let text = text.as_str();
        let pad = usize::from(area.width).saturating_sub(text.chars().count());
        let x = area.x + u16::try_from(pad).unwrap_or(0);
        buf.set_stringn(x, area.y, text, usize::from(area.right() - x), Style::new());
    }
}

/// A reading's text, on the stack.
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
