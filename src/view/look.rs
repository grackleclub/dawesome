//! How the TUI marks and colours what it draws, fixed for a session.

use ratatui::style::{Color, Style};
use ratatui::text::Span;

use crate::session::Mode;
use crate::spec::TuiConfig;

pub(crate) struct Look {
    pub(crate) marks: miette::ThemeCharacters,
    /// a shortcut key where it shows, in `NAVIGATE`
    pub(crate) shortcut: Color,
    /// `NAVIGATE`'s tab and focus; the scene title and menu in every mode
    pub(crate) navigate: Color,
    pub(crate) instrument: Color,
    pub(crate) warn: Color,
    pub(crate) error: Color,
    /// what recedes: a monitor's dots, a node with no tap
    pub(crate) dim: Color,
    /// a muted node's spectrograph
    pub(crate) muted: Color,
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
            muted: config.colour_muted,
        }
    }

    /// Plain in `INSTRUMENT`, where a shortcut key is a note key.
    pub(crate) fn key(&self, mode: Mode) -> Style {
        match mode {
            Mode::Navigate => Style::new().fg(self.shortcut),
            Mode::Instrument => Style::new(),
        }
    }
}

/// Spans without a colour of their own draw in the terminal's ink, not a
/// coloured border's.
pub(crate) fn own_ink<'s, 'a: 's>(spans: impl IntoIterator<Item = &'s mut Span<'a>>) {
    for span in spans {
        span.style.fg = span.style.fg.or(Some(Color::Reset));
    }
}

#[cfg(test)]
mod tests;
