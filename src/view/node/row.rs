//! One line a node lists: a key at its left, a value at its right.

use ratatui::buffer::Buffer;
use ratatui::style::{Modifier, Style};

/// Cells between a key and its value when both fit.
const GAP: usize = 2;

/// One line a node lists: `key` at its left and `value` right-aligned to
/// its right. A row too narrow for both cuts the value from its left,
/// never the key.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Row {
    pub(crate) key: String,
    pub(crate) value: String,
    /// drawn dim
    pub(crate) dim: bool,
}

impl Row {
    /// A row of `key` alone.
    pub(crate) fn line(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            ..Self::default()
        }
    }

    pub(crate) fn pair(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
            dim: false,
        }
    }

    /// The cells it takes with nothing cut.
    pub(crate) fn width(&self) -> usize {
        let (key, value) = (self.key.chars().count(), self.value.chars().count());
        match (key, value) {
            (0, value) => value,
            (key, 0) => key,
            (key, value) => key + GAP + value,
        }
    }

    /// Draws it `width` cells wide from `x`, `y`.
    pub(crate) fn draw(&self, x: u16, y: u16, width: u16, buf: &mut Buffer) {
        let style = match self.dim {
            true => Style::new().add_modifier(Modifier::DIM),
            false => Style::new(),
        };
        let width = usize::from(width);
        let key = self.key.chars().count().min(width);
        buf.set_stringn(x, y, &self.key, width, style);
        // a cell apart from the key, at least
        let room = match key {
            0 => width,
            key => width.saturating_sub(key + 1),
        };
        let count = self.value.chars().count();
        let shown: String = self
            .value
            .chars()
            .skip(count.saturating_sub(room))
            .collect();
        let at = width - shown.chars().count();
        let at = x.saturating_add(u16::try_from(at).unwrap_or(u16::MAX));
        buf.set_stringn(at, y, &shown, room, style);
    }
}
