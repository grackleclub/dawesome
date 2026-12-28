//! One node of the graph: small in the graph, large when zoomed. Either
//! clips what does not fit.

use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Widget};

use crate::graph::Monitor;
use crate::spec::Key;
use crate::view::look::own_ink;
use crate::view::monitor::Tinies;

mod row;
#[cfg(test)]
mod tests;

pub(crate) use row::Row;

/// Cells a small node's stack takes across.
const STACK: usize = 21;
const PEAK_SMALL: usize = 5;
/// Borders included.
const PEAK: u16 = 8;
/// Borders included: the notes over the meter.
const TUNER: u16 = 4;
/// Borders included.
const HISTORY: u16 = 4;

/// Cells a tapped node is at least, borders included: both border words
/// as keys around every monitor's key, `└ i posPt z ┘`. Holding it whatever
/// shows keeps a node from growing when it takes focus.
pub(crate) const TRAY: usize = 13;

/// A monitor's name, and the rows it takes in a small node's stack.
pub(crate) fn word(monitor: Monitor) -> (&'static str, u16) {
    match monitor {
        Monitor::Peak => ("peak", 0),
        Monitor::Oscilloscope => ("oscilloscope", 3),
        Monitor::Spectrum => ("spectrum", 3),
        Monitor::PeakHistory => ("Peak (history)", 3),
        Monitor::Tuner => ("tuner", 3),
    }
}

/// Cells a small node takes across.
pub(crate) fn width(title: usize, body: &[Row], monitors: &[Monitor]) -> usize {
    let text = |n: usize| match n {
        0 => 0,
        n => n + 2,
    };
    let body = body.iter().map(Row::width);
    let peak = monitors.contains(&Monitor::Peak);
    let stack = monitors.iter().any(|&m| m != Monitor::Peak);
    let monitors = usize::from(peak) * PEAK_SMALL + usize::from(stack) * STACK;
    let parts = [text(title), body.max().unwrap_or(0), monitors];
    parts.into_iter().max().unwrap_or(0) + 4
}

/// Rows a small node takes down, at least one.
pub(crate) fn height(body: &[Row], monitors: &[Monitor]) -> u16 {
    let stack: u16 = monitors.iter().map(|&m| word(m).1).sum();
    let peak = if monitors.contains(&Monitor::Peak) {
        3
    } else {
        0
    };
    let lines = match monitors {
        [] => u16::try_from(body.len()).unwrap_or(u16::MAX),
        _ => stack.max(peak),
    };
    lines.max(1).saturating_add(2)
}

/// A node, drawn small in the graph or large when zoomed. Small, the peak's
/// name sits over a bar down its left, and the other monitors stack to its
/// right, each named over its graph.
pub(crate) struct Node<'a> {
    pub(crate) title: &'a str,
    /// past it, `title` is cut to one fewer and `…`
    pub(crate) cap: usize,
    pub(crate) focus: Style,
    pub(crate) label: Style,
    /// what a node without monitors shows
    pub(crate) body: &'a [Row],
    /// in drawing order
    pub(crate) monitors: &'a [Monitor],
    /// the monitors a tap could show and does not, in drawing order
    pub(crate) hidden: &'a [Monitor],
    /// by `Monitor as usize`
    pub(crate) keys: &'a [Option<Key>; Monitor::COUNT],
    pub(crate) badge: Style,
    /// by `Monitor as usize`
    pub(crate) tinies: &'a Tinies<'a>,
    /// percent of a large node's graphs the spectrum takes
    pub(crate) spectrum: u16,
    /// each monitor in its own titled box: the peak down the left, the
    /// oscilloscope over the spectrum over a short peak history over a
    /// short tuner
    pub(crate) large: bool,
    /// the sides an edge cut off, drawn open
    pub(crate) cut: Cut,
    pub(crate) words: Option<&'a Words<'a>>,
    /// dim at the bottom border's right end; left off when it cannot fit
    pub(crate) overflow: &'a str,
}

/// Which sides of a node's box lie past what it is drawn in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Cut {
    pub(crate) right: bool,
    pub(crate) bottom: bool,
}

/// A bottom border's words, each in full and as its key. Both full when
/// they fit, else both short, else neither. Between them sits the tray:
/// the key of each hidden monitor, left off when it cannot fit.
pub(crate) struct Words<'a> {
    pub(crate) left: Option<[Line<'a>; 2]>,
    pub(crate) right: Option<[Line<'a>; 2]>,
}

impl Node<'_> {
    fn has(&self, monitor: Monitor) -> bool {
        self.monitors.contains(&monitor)
    }

    fn named(&self, monitor: Monitor) -> Line<'static> {
        let (name, _) = word(monitor);
        let at = match self.keys[monitor as usize] {
            Some(Key::Char(ch)) => name.find(ch),
            _ => None,
        };
        match at {
            Some(i) => Line::from(vec![
                Span::raw(&name[..i]),
                Span::styled(&name[i..=i], self.badge),
                Span::raw(&name[i + 1..]),
            ]),
            None => Line::from(name),
        }
    }

    /// Where each title went, by `Monitor as usize`.
    fn draw_small(&self, inner: Rect, buf: &mut Buffer) -> [Rect; Monitor::COUNT] {
        let mut titles = [Rect::default(); Monitor::COUNT];
        let mut stack = inner;
        if self.has(Monitor::Peak) {
            let [peak, rule, rest] = Layout::horizontal([
                Constraint::Length(4),
                Constraint::Length(1),
                Constraint::Min(0),
            ])
            .areas(inner);
            let [name, bar] =
                Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(peak);
            let named = self.named(Monitor::Peak);
            titles[Monitor::Peak as usize] = title_at(name, &named);
            named.render(name, buf);
            self.tinies[Monitor::Peak as usize].render(bar, buf);
            if rule.width > 0 {
                for y in rule.top()..rule.bottom() {
                    buf.set_stringn(rule.x, y, "│", 1, Style::new());
                }
            }
            stack = rest;
        }
        let stack = Rect {
            x: stack.x.saturating_add(1).min(stack.right()),
            width: stack.width.saturating_sub(2),
            ..stack
        };
        for (y, row) in (stack.y..stack.bottom()).zip(self.body) {
            row.draw(stack.x, y, stack.width, buf);
        }
        let mut y = stack.y;
        for &monitor in self.monitors.iter().filter(|&&m| m != Monitor::Peak) {
            let rows = word(monitor).1;
            let part = Rect {
                y,
                height: rows,
                ..stack
            }
            .intersection(stack);
            y = y.saturating_add(rows);
            if part.is_empty() {
                break;
            }
            let named = self.named(monitor);
            let [_, graph] =
                Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(part);
            titles[monitor as usize] = title_at(part, &named);
            named.render(part, buf);
            self.tinies[monitor as usize].render(graph, buf);
        }
        titles
    }

    /// Where each title went, by `Monitor as usize`.
    fn draw_large(&self, inner: Rect, buf: &mut Buffer) -> [Rect; Monitor::COUNT] {
        let mut titles = [Rect::default(); Monitor::COUNT];
        let mut boxed = |monitor: Monitor, area: Rect, buf: &mut Buffer| {
            let mut title = self.named(monitor);
            title.spans.insert(0, Span::raw(" "));
            title.spans.push(Span::raw(" "));
            let wide = u16::try_from(title.width()).unwrap_or(u16::MAX);
            let room = area.width.saturating_sub(2);
            if area.height > 0 && room > 0 {
                titles[monitor as usize] = Rect::new(area.x + 1, area.y, wide.min(room), 1);
            }
            let block = Block::bordered().title(title);
            let inside = block.inner(area);
            block.render(area, buf);
            self.tinies[monitor as usize].render(inside, buf);
        };
        let peak = if self.has(Monitor::Peak) { PEAK } else { 0 };
        let [left, rest] =
            Layout::horizontal([Constraint::Length(peak), Constraint::Min(0)]).areas(inner);
        if self.has(Monitor::Peak) {
            boxed(Monitor::Peak, left, buf);
        }
        let (scope, spectrum, history, tuner) = (
            self.has(Monitor::Oscilloscope),
            self.has(Monitor::Spectrum),
            self.has(Monitor::PeakHistory),
            self.has(Monitor::Tuner),
        );
        // the tuner takes a short box only under another monitor
        let tuner_rows = match (tuner, scope || spectrum || history) {
            (false, _) => 0,
            (true, true) => TUNER,
            (true, false) => rest.height,
        };
        // the history takes a short box under a graph, else what is left
        let history_rows = match (history, scope || spectrum) {
            (false, _) => 0,
            (true, true) => HISTORY,
            (true, false) => rest.height.saturating_sub(tuner_rows),
        };
        let share = match (scope, spectrum) {
            (true, true) => self.spectrum.min(100),
            (false, _) => 100,
            (true, false) => 0,
        };
        let [graphs, middle, bottom] = Layout::vertical([
            Constraint::Min(0),
            Constraint::Length(history_rows),
            Constraint::Length(tuner_rows),
        ])
        .areas(rest);
        let [upper, lower] =
            Layout::vertical([Constraint::Percentage(100 - share), Constraint::Min(0)])
                .areas(graphs);
        if scope {
            boxed(Monitor::Oscilloscope, upper, buf);
        }
        if spectrum {
            boxed(Monitor::Spectrum, lower, buf);
        }
        if history {
            boxed(Monitor::PeakHistory, middle, buf);
        }
        if tuner {
            boxed(Monitor::Tuner, bottom, buf);
        }
        titles
    }
}

/// Where a node drew what names a key; empty when not drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Placed {
    pub(crate) left: Rect,
    pub(crate) right: Rect,
    pub(crate) titles: [Rect; Monitor::COUNT],
    pub(crate) mute: Rect,
}

impl Widget for Node<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        self.draw(area, buf);
    }
}

impl Node<'_> {
    /// Draw the node, and say where what names a key went.
    pub(crate) fn draw(&self, area: Rect, buf: &mut Buffer) -> Placed {
        let mut placed = Placed::default();
        let area = area.intersection(buf.area);
        if area.is_empty() {
            return placed;
        }
        let mut borders = Borders::ALL;
        if self.cut.right {
            borders -= Borders::RIGHT;
        }
        if self.cut.bottom {
            borders -= Borders::BOTTOM;
        }
        let block = Block::new().borders(borders).border_style(self.focus);
        let inner = block.inner(area);
        block.render(area, buf);
        self.draw_title(area, buf);
        if self.cut.right && area.width > 1 {
            buf.set_stringn(area.right() - 1, area.y, "›", 1, self.focus);
        }
        placed.titles = match self.large {
            true => self.draw_large(inner, buf),
            false => self.draw_small(inner, buf),
        };
        // the bottom border holds these, so a box cut there has none
        if !self.cut.bottom {
            let overflow = self.draw_overflow(area, buf);
            (placed.left, placed.right) = self.draw_words(area, overflow, &mut placed.titles, buf);
        }
        placed
    }

    fn draw_title(&self, area: Rect, buf: &mut Buffer) {
        let title = self.title;
        let (head, mark) = match title.char_indices().nth(self.cap) {
            Some(_) => {
                let keep = self.cap.saturating_sub(1);
                let at = title
                    .char_indices()
                    .nth(keep)
                    .map_or(title.len(), |(i, _)| i);
                (&title[..at], "…")
            }
            None => (title, ""),
        };
        let mut x = area.x + 1;
        let mut room = usize::from(area.width.saturating_sub(2));
        for piece in [" ", head, mark, " "] {
            if room == 0 {
                break;
            }
            let (end, _) = buf.set_stringn(x, area.y, piece, room, self.label);
            room -= usize::from(end - x);
            x = end;
        }
    }

    /// Returns the cells it takes; 0 when left off.
    fn draw_overflow(&self, area: Rect, buf: &mut Buffer) -> usize {
        let wide = match self.overflow.chars().count() {
            0 => return 0,
            n => n + 2,
        };
        if area.height < 2 || wide + 4 > usize::from(area.width) {
            return 0;
        }
        let word = Line::from(Span::styled(
            format!(" {} ", self.overflow),
            Style::new().add_modifier(ratatui::style::Modifier::DIM),
        ));
        let x = area.right() - 2 - u16::try_from(wide).unwrap_or(u16::MAX);
        put(buf, x, area.bottom() - 1, &word);
        wide + 1
    }

    /// The key of each hidden monitor that has one, in drawing order.
    fn tray(&self) -> Vec<(Monitor, char)> {
        (self.hidden.iter())
            .filter_map(|&monitor| match self.keys[monitor as usize] {
                Some(Key::Char(key)) => Some((monitor, key)),
                _ => None,
            })
            .collect()
    }

    /// Where the left word and the right one went; empty when left off.
    /// Each tray key's cell goes in `titles`, where its monitor's title
    /// would be.
    fn draw_words(
        &self,
        area: Rect,
        overflow: usize,
        titles: &mut [Rect; Monitor::COUNT],
        buf: &mut Buffer,
    ) -> (Rect, Rect) {
        let none = (Rect::default(), Rect::default());
        let Some(words) = self.words.filter(|_| area.height > 1) else {
            return none;
        };
        let room = usize::from(area.width).saturating_sub(overflow);
        let width = |words: &Option<[Line; 2]>, form: usize| {
            words.as_ref().map_or(0, |word| word[form].width())
        };
        let tray = self.tray();
        // a word brings its own spaces; a bare end of the tray takes one
        let pads = usize::from(words.left.is_none()) + usize::from(words.right.is_none());
        let trayed = |form: usize, margin: usize| {
            let wide = width(&words.left, form) + tray.len() + pads + width(&words.right, form);
            !tray.is_empty() && wide + 2 * margin <= room
        };
        let bare = |form: usize| match (&words.left, &words.right) {
            (Some(left), Some(right)) => left[form].width() + right[form].width() + 5 <= room,
            (Some(one), None) | (None, Some(one)) => one[form].width() + 4 <= room,
            (None, None) => false,
        };
        // with the tray, tight against the corners before without it
        let fit = [(0, 2), (1, 2), (1, 1)]
            .into_iter()
            .find(|&(form, margin)| trayed(form, margin))
            .map(|(form, margin)| (form, margin, true))
            .or_else(|| (0..2).find(|&form| bare(form)).map(|form| (form, 2, false)));
        let Some((form, margin, trayed)) = fit else {
            return none;
        };
        let y = area.bottom() - 1;
        let edge = u16::try_from(margin).unwrap_or(u16::MAX);
        let (mut left_at, mut right_at) = none;
        if let Some(right) = &words.right {
            let right = &right[form];
            let at = right.width() + overflow;
            let x = area.right() - edge - u16::try_from(at).unwrap_or(u16::MAX);
            right_at = put(buf, x, y, right);
        }
        let mut x = area.x + edge;
        if let Some(left) = &words.left {
            left_at = put(buf, x, y, &left[form]);
            x = left_at.right();
        }
        if trayed {
            let lead = if words.left.is_none() { " " } else { "" };
            // the right word's own space ends it only where they touch
            let end = usize::from(x) + lead.len() + tray.len();
            let touches = words.right.is_some() && end == usize::from(right_at.x);
            let tail = if touches { "" } else { " " };
            let mut spans = vec![Span::raw(lead)];
            for (i, &(monitor, key)) in tray.iter().enumerate() {
                spans.push(Span::styled(key.to_string(), self.badge));
                let at = x + u16::try_from(lead.len() + i).unwrap_or(u16::MAX);
                titles[monitor as usize] = Rect::new(at, y, 1, 1);
            }
            spans.push(Span::raw(tail));
            put(buf, x, y, &Line::from(spans));
        }
        (left_at, right_at)
    }
}

/// The cells `named` takes on `area`'s top row.
fn title_at(area: Rect, named: &Line) -> Rect {
    let wide = u16::try_from(named.width()).unwrap_or(u16::MAX);
    match area.is_empty() {
        true => Rect::default(),
        false => Rect::new(area.x, area.y, wide.min(area.width), 1),
    }
}

/// The border under `word` may be colored; only its dashes take that.
fn put(buf: &mut Buffer, x: u16, y: u16, word: &Line) -> Rect {
    let mut word = word.clone();
    own_ink(&mut word.spans);
    let wide = u16::try_from(word.width()).unwrap_or(u16::MAX);
    let (end, _) = buf.set_line(x, y, &word, wide);
    Rect::new(x, y, end.saturating_sub(x), 1)
}
