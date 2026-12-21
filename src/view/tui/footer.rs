//! The footer: one line under every pane, always shown. The mode, the
//! newest warning or error, and the session's counts of both.

use ratatui::widgets::Widget;

use super::*;
use crate::log::queue::Counts;
use crate::session::Mode;

/// The newest warn or error event, from when it arrived until it fades.
pub(super) struct Latest {
    fade: Duration,
    flash: Duration,
    /// how long an alert stays reversed, then plain, while it flashes
    blink: Duration,
    message: String,
    severity: Severity,
    alert: bool,
    /// `None` before the first
    at: Option<Instant>,
}

impl Latest {
    /// A message shows for `fade`; an alert flashes for `flash` of that,
    /// toggling every `blink`.
    pub(super) fn new(fade: Duration, flash: Duration, blink: Duration) -> Self {
        Self {
            fade,
            flash,
            blink,
            message: String::new(),
            severity: Severity::Warn,
            alert: false,
            at: None,
        }
    }

    /// Keep `event` as the newest when it is a warn or an error.
    pub(super) fn saw(&mut self, event: &Event, at: Instant) {
        if event.severity < Severity::Warn {
            return;
        }
        self.message.clone_from(&event.message);
        self.severity = event.severity;
        self.alert = event.alert();
        self.at = Some(at);
    }

    /// The message as of `now`, its severity, and whether it is drawn
    /// reversed: an alert's flash toggles every `blink`. `None` once it
    /// has faded.
    pub(super) fn at(&self, now: Instant) -> Option<(&str, Severity, bool)> {
        let age = now.saturating_duration_since(self.at?);
        if age >= self.fade {
            return None;
        }
        // settings keep blink above 0; max(1) guards a hand-made config
        let phase = age.as_millis() / self.blink.as_millis().max(1);
        let reversed = self.alert && age < self.flash && phase.is_multiple_of(2);
        Some((&self.message, self.severity, reversed))
    }
}

/// The footer line: the mode as a block in its colour, then in
/// `INSTRUMENT` what plays and its octave, then the first of: the model's
/// notice, the newest message, the config notice. The counts sit at the
/// right edge.
pub(super) struct Footer<'a> {
    pub(super) mode: Mode,
    /// the focused voice's label, while the keyboard plays it
    pub(super) instrument: Option<&'a str>,
    /// the shift, and whether it is the one the keyboard started at
    pub(super) octave: (i32, bool),
    /// from [`Latest::at`]
    pub(super) message: Option<(&'a str, Severity, bool)>,
    pub(super) counts: Counts,
    /// what a key could not do; shown over `message`
    pub(super) notice: Option<&'a str>,
    /// about the config; shown only while there is no `message`
    pub(super) config: Option<&'a str>,
    pub(super) look: &'a Look,
}

/// `⚠ 1  × 0 `, each in its colour once it moves; the warnings only when
/// `warnings`.
pub(super) fn counts(look: &Look, counts: Counts, warnings: bool) -> Vec<Span<'static>> {
    let count = |mark: &str, count: u64, colour: Color| {
        let style = match count {
            0 => Style::new(),
            _ => Style::new().fg(colour),
        };
        Span::styled(format!("{mark} {count}"), style)
    };
    let mut spans = Vec::new();
    if warnings {
        spans.push(count(&look.marks.warning, counts.warn, look.warn));
        spans.push(Span::raw("  "));
    }
    spans.push(count(&look.marks.error, counts.error, look.error));
    spans.push(Span::raw(" "));
    spans
}

impl Footer<'_> {
    /// `⚠ 1  × 0`, each in its colour once it moves.
    pub(super) fn counts_line(&self) -> Line<'static> {
        Line::from(counts(self.look, self.counts, true))
    }

    pub(super) fn left(&self) -> Line<'static> {
        let (name, colour) = match self.mode {
            Mode::Normal => ("NORMAL", self.look.normal),
            Mode::Instrument => ("INSTRUMENT", self.look.instrument),
        };
        let mut spans = vec![Span::styled(
            format!(" {name} "),
            Style::new().fg(colour).reversed(),
        )];
        if let (Mode::Instrument, Some(instrument)) = (self.mode, self.instrument) {
            let (octave, _) = self.octave;
            spans.push(Span::raw(format!(" {instrument} {octave:+} ")));
        }
        let notice = |text: &str| Span::styled(format!(" {text}"), Style::new().fg(self.look.warn));
        match (self.notice, self.message) {
            (Some(text), _) => spans.push(notice(text)),
            (None, Some((message, severity, reversed))) => {
                let colour = match severity {
                    Severity::Error => self.look.error,
                    _ => self.look.warn,
                };
                let style = match reversed {
                    true => Style::new().fg(colour).reversed(),
                    false => Style::new().fg(colour),
                };
                spans.push(Span::raw(" "));
                spans.push(Span::styled(message.to_string(), style));
            }
            (None, None) => spans.extend(self.config.map(notice)),
        }
        Line::from(spans)
    }
}

impl Widget for Footer<'_> {
    fn render(self, area: Rect, buf: &mut ratatui::buffer::Buffer) {
        let counts = self.counts_line();
        let width = u16::try_from(counts.width()).unwrap_or(u16::MAX);
        let [left, right] =
            Layout::horizontal([Constraint::Min(0), Constraint::Length(width)]).areas(area);
        self.left().render(left, buf);
        counts.render(right, buf);
    }
}
