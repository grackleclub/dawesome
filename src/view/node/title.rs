//! A node's title on its top border.

use ratatui::layout::Rect;

/// What follows a title cut to its cap.
pub(super) const MARK: &str = "…";

/// A title as its border shows it, a space either side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Title<'a> {
    /// the cells it may take, between the corners; it is clipped to them
    pub(super) at: Rect,
    pub(super) head: &'a str,
    /// [`MARK`] when cut, else empty
    pub(super) mark: &'static str,
}

/// `title` whole when it is within `cap` chars, else cut to one fewer
/// and [`MARK`].
pub(super) fn cut(title: &str, cap: usize) -> (&str, &'static str) {
    match title.char_indices().nth(cap) {
        Some(_) => {
            let keep = cap.saturating_sub(1);
            let at = title
                .char_indices()
                .nth(keep)
                .map_or(title.len(), |(i, _)| i);
            (&title[..at], MARK)
        }
        None => (title, ""),
    }
}

/// `title` on `area`'s top border.
pub(super) fn title(area: Rect, title: &str, cap: usize) -> Title<'_> {
    let (head, mark) = cut(title, cap);
    Title {
        at: Rect::new(area.x + 1, area.y, area.width.saturating_sub(2), 1),
        head,
        mark,
    }
}
