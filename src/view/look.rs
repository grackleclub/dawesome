//! How the TUI marks and colors what it draws, fixed for a session.

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Span;

use crate::session::Mode;
use crate::spec::{Colors, TuiConfig};
use crate::view::log::Ink;

pub(crate) struct Look {
    pub(crate) marks: miette::ThemeCharacters,
    pub(crate) color: Colors,
}

impl Look {
    pub(crate) fn new(config: &TuiConfig) -> Self {
        Self {
            marks: miette::ThemeCharacters::unicode(),
            color: config.colors,
        }
    }

    /// Each color, to read or replace them all.
    fn colors(&mut self) -> [&mut Color; 46] {
        let c = &mut self.color;
        [
            &mut c.navigate,
            &mut c.instrument,
            &mut c.shortcut,
            &mut c.peak_active,
            &mut c.peak_warn,
            &mut c.peak_clip,
            &mut c.peak_muted,
            &mut c.peak_floor,
            &mut c.scope_active,
            &mut c.scope_muted,
            &mut c.scope_grid,
            &mut c.scope_floor,
            &mut c.spectrum_active,
            &mut c.spectrum_muted,
            &mut c.spectrum_floor,
            &mut c.tuner_exact,
            &mut c.tuner_near,
            &mut c.tuner_off,
            &mut c.tuner_none,
            &mut c.tuner_grid,
            &mut c.graph_inactive,
            &mut c.graph_live,
            &mut c.fps_ok,
            &mut c.fps_bad,
            &mut c.meter_ok,
            &mut c.meter_warn,
            &mut c.meter_danger,
            &mut c.meter_inactive,
            &mut c.meter_max,
            &mut c.log_error,
            &mut c.log_warn,
            &mut c.log_info,
            &mut c.log_debug,
            &mut c.log_trace,
            &mut c.log_inactive,
            &mut c.popup_border,
            &mut c.popup_background,
            &mut c.popup_key,
            &mut c.popup_text,
            &mut c.popup_under,
            &mut c.key_white,
            &mut c.key_black,
            &mut c.key_background,
            &mut c.key_pressed,
            &mut c.key_above,
            &mut c.key_below,
        ]
    }

    /// How many colors are `#rrggbb`.
    pub(crate) fn hex(&mut self) -> usize {
        let background = usize::from(matches!(self.color.background, Some(Color::Rgb(..))));
        self.colors()
            .into_iter()
            .filter(|color| matches!(color, Color::Rgb(..)))
            .count()
            + background
    }

    /// For a terminal without 24-bit color: each `#rrggbb` as its nearest
    /// xterm-256 color. Names and indices are the terminal's own already.
    pub(crate) fn approximated(mut self) -> Self {
        let near = |color: &mut Color| {
            if let Color::Rgb(r, g, b) = *color {
                *color = Color::Indexed(nearest(r, g, b));
            }
        };
        for color in self.colors() {
            near(color);
        }
        if let Some(background) = self.color.background.as_mut() {
            near(background);
        }
        self
    }

    /// A piece of a logged event's color in the log pane.
    pub(crate) fn ink(&self, ink: Ink) -> Color {
        match ink {
            Ink::Dim => self.color.log_inactive,
            Ink::Error => self.color.log_error,
            Ink::Warn => self.color.log_warn,
            Ink::Info => self.color.log_info,
            Ink::Debug => self.color.log_debug,
            Ink::Trace => self.color.log_trace,
        }
    }

    /// A meter's `ok`, then `warn` at `warn`, then `danger` at `danger`.
    pub(crate) fn health(&self, value: f32, warn: f32, danger: f32) -> Color {
        match value {
            value if value < warn => self.color.meter_ok,
            value if value < danger => self.color.meter_warn,
            _ => self.color.meter_danger,
        }
    }

    /// Plain in `INSTRUMENT`, where a shortcut key is a note key.
    pub(crate) fn key(&self, mode: Mode) -> Style {
        match mode {
            Mode::Navigate => shortcut(self.color.shortcut),
            Mode::Instrument => Style::new(),
        }
    }
}

/// A shortcut key drawn in `color`.
pub(crate) fn shortcut(color: Color) -> Style {
    Style::new().fg(color).add_modifier(Modifier::BOLD)
}

/// Whether the terminal draws 24-bit color, from `COLORTERM`'s value.
/// When it does not and some color is `#rrggbb`, says so once.
pub(crate) fn depth(config: &TuiConfig, colorterm: Option<&str>) -> bool {
    let truecolor = matches!(colorterm, Some("truecolor" | "24bit"));
    let hex = Look::new(config).hex();
    if !truecolor && hex > 0 {
        tracing::warn!(
            target: "tui",
            colorterm,
            hex,
            "no 24-bit color; hex colors approximated"
        );
    }
    truecolor
}

/// The xterm-256 index nearest `r g b`, from the 6×6×6 cube and the gray
/// ramp; 0 to 15 are left out, since each terminal sets its own.
fn nearest(r: u8, g: u8, b: u8) -> u8 {
    const LEVELS: [i32; 6] = [0, 95, 135, 175, 215, 255];
    let distance = |(x, y, z): (i32, i32, i32)| {
        (x - i32::from(r)).pow(2) + (y - i32::from(g)).pow(2) + (z - i32::from(b)).pow(2)
    };
    let level = |c: u8| {
        (0..6)
            .min_by_key(|&i| (LEVELS[i] - i32::from(c)).abs())
            .unwrap_or(0)
    };
    let (i, j, k) = (level(r), level(g), level(b));
    let cube = (16 + 36 * i + 6 * j + k, (LEVELS[i], LEVELS[j], LEVELS[k]));
    let gray = (0..24)
        .map(|n| {
            (
                232 + n,
                (8 + 10 * n as i32, 8 + 10 * n as i32, 8 + 10 * n as i32),
            )
        })
        .min_by_key(|&(_, rgb)| distance(rgb))
        .unwrap_or((232, (8, 8, 8)));
    let (index, _) = [cube, gray]
        .into_iter()
        .min_by_key(|&(_, rgb)| distance(rgb))
        .unwrap_or(cube);
    index as u8
}

/// Spans without a color of their own draw in the terminal's ink, not a
/// colored border's.
pub(crate) fn own_ink<'s, 'a: 's>(spans: impl IntoIterator<Item = &'s mut Span<'a>>) {
    for span in spans {
        span.style.fg = span.style.fg.or(Some(Color::Reset));
    }
}

#[cfg(test)]
mod tests;
