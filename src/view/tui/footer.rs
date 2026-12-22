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

/// The footer, along the lowest pane's bottom border between its corners:
/// a tab with the mode in its colour, and in `INSTRUMENT` what plays and
/// its octave; then the first of the model's notice, the newest message,
/// the config notice; then the counts near the right end, and the key that
/// shows the diagnostics pane. Too narrow, the message is cut first, then
/// the tab's voice and octave, then the diagnostics key.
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
    /// the key that shows and hides the diagnostics pane, named after the
    /// counts so it can be found
    pub(super) diagnostics: Option<Key>,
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

/// Border after the counts and the diagnostics key, before the corner.
const TAIL: usize = 1;

impl Footer<'_> {
    /// `⚠ 1  × 0`, each in its colour once it moves.
    pub(super) fn counts_line(&self) -> Line<'static> {
        Line::from(counts(self.look, self.counts, true))
    }

    /// ` NAV `, or ` INSTRUMENT · morph ` while a voice plays and `full`,
    /// its octave beside it when not 0: ` INSTRUMENT · morph +1 `. In the
    /// mode's colour.
    fn tab(&self, full: bool) -> Span<'static> {
        let (name, colour) = match self.mode {
            Mode::Navigate => ("NAV", self.look.navigate),
            Mode::Instrument => ("INSTRUMENT", self.look.instrument),
        };
        let text = match (self.mode, self.instrument) {
            (Mode::Instrument, Some(instrument)) if full => {
                let (octave, _) = self.octave;
                match octave {
                    0 => format!(" {name} · {instrument} "),
                    octave => format!(" {name} · {instrument} {octave:+} "),
                }
            }
            _ => format!(" {name} "),
        };
        Span::styled(text, Style::new().fg(colour).reversed())
    }

    /// What follows the tab, and how it draws: the notice, else the
    /// message, flashing as [`Latest::at`] says, else the config notice.
    /// With it, the message's severity when it is the message.
    fn said(&self) -> Option<(&str, Style, Option<Severity>)> {
        let notice = Style::new().fg(self.look.warn);
        match (self.notice, self.message) {
            (Some(text), _) => Some((text, notice, None)),
            (None, Some((message, severity, reversed))) => {
                let colour = match severity {
                    Severity::Error => self.look.error,
                    _ => self.look.warn,
                };
                let style = match reversed {
                    true => Style::new().fg(colour).reversed(),
                    false => Style::new().fg(colour),
                };
                Some((message, style, Some(severity)))
            }
            (None, None) => self.config.map(|text| (text, notice, None)),
        }
    }
}

/// Where the footer drew what a click can land on, each empty when not
/// drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Placed {
    pub(super) tab: Rect,
    /// the newest warn or error, and its severity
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
    /// Draw the footer in `area`, and say where its parts went.
    pub(super) fn draw(self, area: Rect, buf: &mut ratatui::buffer::Buffer) -> Placed {
        let line = ratatui::symbols::line::NORMAL.horizontal;
        let width = usize::from(area.width);
        let right = |key: bool| {
            let mut spans = vec![Span::raw(" ")];
            spans.extend(self.counts_line().spans);
            if key {
                let style = self.look.key(self.mode);
                spans.extend(keyed("diagnostics", self.diagnostics, style).spans);
            }
            spans.push(Span::raw(line.repeat(TAIL)));
            Line::from(spans)
        };
        // a dash either side of the tab
        let fixed = |tab: &Span, right: &Line| tab.width() + 2 + right.width();
        // cut in turn: the message, the tab's voice, the diagnostics key
        let full = self.tab(true);
        let full_width = full.width();
        let (mut tab, mut counts) = (full, right(true));
        if fixed(&tab, &counts) > width {
            tab = self.tab(false);
        }
        if fixed(&tab, &counts) > width {
            counts = right(false);
        }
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
        // ` `, the warn count, its gap, the error count, ` `, then the
        // diagnostics key when it fits, then the tail
        let counted = spans.len();
        let keyed = counts.spans.len() > 6;
        spans.extend(counts.spans);
        // the border under it may be coloured; only its dashes take that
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
            warn: at(counted + 1..counted + 2),
            error: at(counted + 3..counted + 4),
            diagnostics: match keyed {
                true => at(counted + 5..spans.len() - 1),
                false => Rect::default(),
            },
        };
        Line::from(spans).render(area, buf);
        placed
    }
}
