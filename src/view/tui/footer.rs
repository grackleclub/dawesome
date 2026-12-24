//! The footer: one line under every pane, always shown.

use ratatui::widgets::Widget;

use super::*;
use crate::log::queue::Counts;
use crate::session::Mode;

/// The newest warn or error event, until it fades.
pub(super) struct Latest {
    fade: Duration,
    flash: Duration,
    blink: Duration,
    message: String,
    severity: Severity,
    alert: bool,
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

    pub(super) fn saw(&mut self, event: &Event, at: Instant) {
        if event.severity < Severity::Warn {
            return;
        }
        self.message.clone_from(&event.message);
        self.severity = event.severity;
        self.alert = event.alert();
        self.at = Some(at);
    }

    /// The message, its severity, and whether it draws reversed. `None`
    /// once faded.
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

/// The footer along the lowest pane's bottom border: a tab with the mode
/// in its color, and in `INSTRUMENT` the voices played; the newest
/// notice, warning or error; then near the right corner the frame rate,
/// the warn and error counts, and the diagnostics key, always, so the pane
/// can be found. Too
/// narrow, the message is cut first, then the tab's voices, then the
/// diagnostics key.
pub(super) struct Footer<'a> {
    pub(super) mode: Mode,
    /// the voices the keyboard plays, shown in `INSTRUMENT`
    pub(super) instrument: Option<&'a str>,
    pub(super) message: Option<(&'a str, Severity, bool)>,
    pub(super) counts: Counts,
    /// the view's frame rate and its number's style, before the counts
    pub(super) fps: (usize, Style),
    /// shown over `message`
    pub(super) notice: Option<&'a str>,
    /// shown only while there is no `message`
    pub(super) config: Option<&'a str>,
    pub(super) diagnostics: Option<Key>,
    pub(super) look: &'a Look,
}

/// A count's mark, colored once it moves, then its number, plain.
fn count(mark: &str, count: u64, color: Color) -> [Span<'static>; 2] {
    let style = match count {
        0 => Style::new(),
        _ => Style::new().fg(color),
    };
    [
        Span::styled(mark.to_string(), style),
        Span::raw(format!(" {count}")),
    ]
}

pub(super) fn counts(look: &Look, counts: Counts, warnings: bool) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    if warnings {
        spans.extend(count(&look.marks.warning, counts.warn, look.color.log_warn));
        spans.push(Span::raw("  "));
    }
    spans.extend(count(&look.marks.error, counts.error, look.color.log_error));
    spans.push(Span::raw(" "));
    spans
}

const TAIL: usize = 1;

impl Footer<'_> {
    fn tab(&self, full: bool) -> Span<'static> {
        let (name, color) = match self.mode {
            Mode::Navigate => ("NAVIGATE", self.look.color.navigate),
            Mode::Instrument => ("INSTRUMENT", self.look.color.instrument),
        };
        let text = match (self.mode, self.instrument) {
            (Mode::Instrument, Some(instrument)) if full => {
                format!(" {name} · {instrument} ")
            }
            _ => format!(" {name} "),
        };
        Span::styled(text, Style::new().fg(color).reversed())
    }

    /// The notice, else the message, else the config notice, with the
    /// message's severity when it is the message.
    fn said(&self) -> Option<(&str, Style, Option<Severity>)> {
        let notice = Style::new().fg(self.look.color.log_warn);
        match (self.notice, self.message) {
            (Some(text), _) => Some((text, notice, None)),
            (None, Some((message, severity, reversed))) => {
                let color = match severity {
                    Severity::Error => self.look.color.log_error,
                    _ => self.look.color.log_warn,
                };
                let style = match reversed {
                    true => Style::new().fg(color).reversed(),
                    false => Style::new().fg(color),
                };
                Some((message, style, Some(severity)))
            }
            (None, None) => self.config.map(|text| (text, notice, None)),
        }
    }
}

/// Where the footer drew what a click can land on; empty when not drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Placed {
    pub(super) tab: Rect,
    pub(super) message: Option<(Rect, Severity)>,
    pub(super) warn: Rect,
    pub(super) error: Rect,
    pub(super) diagnostics: Rect,
}

impl Widget for Footer<'_> {
    fn render(self, area: Rect, buf: &mut ratatui::buffer::Buffer) {
        self.draw(area, buf);
    }
}

impl Footer<'_> {
    pub(super) fn draw(self, area: Rect, buf: &mut ratatui::buffer::Buffer) -> Placed {
        let line = ratatui::symbols::line::NORMAL.horizontal;
        let width = usize::from(area.width);
        // with where its warn and error counts and diagnostics key went
        let right = |key: bool| {
            let (fps, style) = self.fps;
            let mut spans = vec![
                Span::raw(" "),
                Span::styled(fps.to_string(), style),
                Span::raw(" fps  "),
            ];
            let warn = spans.len();
            spans.extend(count(
                &self.look.marks.warning,
                self.counts.warn,
                self.look.color.log_warn,
            ));
            spans.push(Span::raw("  "));
            let error = spans.len();
            spans.extend(count(
                &self.look.marks.error,
                self.counts.error,
                self.look.color.log_error,
            ));
            spans.push(Span::raw(" "));

            let diagnostics = key.then(|| {
                let start = spans.len();
                let style = self.look.key(self.mode);
                spans.extend(keyed("diagnostics", self.diagnostics, style).spans);
                start..spans.len()
            });
            spans.push(Span::raw(line.repeat(TAIL)));
            (Line::from(spans), warn, error, diagnostics)
        };
        let fixed = |tab: &Span, right: &Line| tab.width() + 2 + right.width();
        let full = self.tab(true);
        let full_width = full.width();
        let (mut tab, mut counts) = (full, right(true));
        if fixed(&tab, &counts.0) > width {
            tab = self.tab(false);
        }
        if fixed(&tab, &counts.0) > width {
            counts = right(false);
        }
        let (counts, warn, error, diagnostics) = counts;
        let mut room = width.saturating_sub(fixed(&tab, &counts));
        let said = self.said().filter(|_| tab.width() == full_width).and_then(
            |(text, style, severity)| {
                // its pads, and at least a cell of it beside the cut mark
                let room = room.checked_sub(2).filter(|&room| room >= 2)?;
                let text = match text.chars().count() {
                    n if n <= room => text.to_string(),
                    _ => text.chars().take(room - 1).chain(['…']).collect(),
                };
                Some((Span::styled(text, style), severity))
            },
        );
        let mut spans = vec![Span::raw(line), tab, Span::raw(line)];
        let mut message = None;
        if let Some((said, severity)) = said {
            room -= said.width() + 2;
            spans.extend([Span::raw(" "), said, Span::raw(" ")]);
            message = severity.map(|severity| (spans.len() - 2, severity));
        }
        spans.push(Span::raw(line.repeat(room)));
        let counted = spans.len();
        spans.extend(counts.spans);
        // the border under it may be colored; only its dashes take that
        own_ink(spans.iter_mut().filter(|span| {
            !span
                .content
                .chars()
                .all(|ch| ch.encode_utf8(&mut [0; 4]) == line)
        }));
        let at = |range| spans_at(area, &spans, range);
        let placed = Placed {
            tab: at(1..2),
            message: message.map(|(i, severity)| (at(i..i + 1), severity)),
            warn: at(counted + warn..counted + warn + 2),
            error: at(counted + error..counted + error + 2),

            diagnostics: diagnostics.map_or(Rect::default(), |keyed| {
                at(counted + keyed.start..counted + keyed.end)
            }),
        };
        Line::from(spans).render(area, buf);
        placed
    }
}
