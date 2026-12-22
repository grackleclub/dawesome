use ratatui::buffer::Buffer;
use ratatui::style::{Modifier, Style};

const GAP: usize = 2;

/// `key` at the left, `value` right-aligned. Too narrow for both, the
/// value is cut from its left, never the key.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Row {
    pub(crate) key: String,
    pub(crate) value: String,
    pub(crate) dim: bool,
}

impl Row {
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

    /// Cells it takes with nothing cut.
    pub(crate) fn width(&self) -> usize {
        let (key, value) = (self.key.chars().count(), self.value.chars().count());
        match (key, value) {
            (0, value) => value,
            (key, 0) => key,
            (key, value) => key + GAP + value,
        }
    }

    pub(crate) fn draw(&self, x: u16, y: u16, width: u16, buf: &mut Buffer) {
        let style = match self.dim {
            true => Style::new().add_modifier(Modifier::DIM),
            false => Style::new(),
        };
        let width = usize::from(width);
        let key = self.key.chars().count().min(width);
        buf.set_stringn(x, y, &self.key, width, style);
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
