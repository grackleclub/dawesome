//! How the TUI marks and colours what it draws, fixed for a session.

use ratatui::style::{Color, Style};
use ratatui::text::Span;

use crate::session::Mode;
use crate::spec::TuiConfig;

pub(crate) struct Look {
    /// the error snippets' marks
    pub(crate) marks: miette::ThemeCharacters,
    /// a shortcut key where it shows, in `NAVIGATE`
    pub(crate) shortcut: Color,
    /// `NAVIGATE`: the footer's mode tab and the focused node; the scene title
    /// and menu in every mode
    pub(crate) navigate: Color,
    /// `INSTRUMENT`: the footer's mode tab and the focused node
    pub(crate) instrument: Color,
    /// a warning in the footer, and its count
    pub(crate) warn: Color,
    /// an error in the footer, and its count
    pub(crate) error: Color,
    /// what recedes: a monitor's dots, a node with no tap
    pub(crate) dim: Color,
}

impl Look {
    pub(crate) fn new(config: &TuiConfig) -> Self {
        Self {
            marks: miette::ThemeCharacters::unicode(),
            shortcut: config.colour_shortcut,
            navigate: config.colour_navigate,
            instrument: config.colour_instrument,
            warn: config.colour_warn,
            error: config.colour_error,
            dim: config.colour_dim,
        }
    }

    /// How a shortcut key draws in `mode`: in its colour in `NAVIGATE`,
    /// plain in `INSTRUMENT`, where it is a note key.
    pub(crate) fn key(&self, mode: Mode) -> Style {
        match mode {
            Mode::Navigate => Style::new().fg(self.shortcut),
            Mode::Instrument => Style::new(),
        }
    }
}

/// Words keep their own ink over a coloured border: each of `spans`
/// without a colour of its own draws in the terminal's, not the border's.
pub(crate) fn own_ink<'s, 'a: 's>(spans: impl IntoIterator<Item = &'s mut Span<'a>>) {
    for span in spans {
        span.style.fg = span.style.fg.or(Some(Color::Reset));
    }
}

#[cfg(test)]
mod tests;
