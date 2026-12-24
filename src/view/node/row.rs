use ratatui::buffer::Buffer;
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;

const GAP: usize = 2;

/// `key` at the left, `value` right-aligned. Too narrow for both, the
/// value is cut from its left, never the key. A `styled` row draws only
/// its own spans, cut from the right.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Row {
    pub(crate) key: String,
    pub(crate) value: String,
    pub(crate) dim: bool,
    pub(crate) styled: Option<Line<'static>>,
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
            ..Self::default()
        }
    }

    pub(crate) fn styled(line: Line<'static>) -> Self {
        Self {
            styled: Some(line),
            ..Self::default()
        }
    }

    /// Cells it takes with nothing cut.
    pub(crate) fn width(&self) -> usize {
        if let Some(line) = &self.styled {
            return line.width();
        }
        let (key, value) = (self.key.chars().count(), self.value.chars().count());
        match (key, value) {
            (0, value) => value,
            (key, 0) => key,
            (key, value) => key + GAP + value,
        }
    }

    pub(crate) fn draw(&self, x: u16, y: u16, width: u16, buf: &mut Buffer) {
        if let Some(line) = &self.styled {
            buf.set_line(x, y, line, width);
            return;
        }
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
