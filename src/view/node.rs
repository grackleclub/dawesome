//! One node of the tree, drawn to fit its area at one of two sizes.
//!
//! Small: a box titled with the node's label, its caption on the bottom
//! border. Inside, the gain's name over a bar down the left, then a stack
//! of the rest: the oscilloscope's name over two rows of its graph, the
//! spectrograph's the same, and the tuner's name beside its reading. A
//! node without monitors lists its own lines. It is as tall as what it
//! shows. Large, when zoomed: each monitor in its own titled box, the
//! gain down the left edge and the rest stacked in the same order. Either
//! clips what does not fit.

use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Widget};

use crate::spec::Key;
use crate::tree::Monitor;
use crate::view::monitor::Tiny;

mod row;
#[cfg(test)]
mod tests;

pub(crate) use row::Row;

/// The cells a small node's stack takes across.
const STACK: usize = 20;
/// The gain's name, then its rule, in a small node.
const GAIN_SMALL: usize = 5;
/// The gain's width in a large node, borders included.
const GAIN: u16 = 8;
/// The tuner's height in a large node, borders included.
const TUNER: u16 = 3;

/// What a monitor is called, and the rows it takes in a small node's
/// stack.
fn word(monitor: Monitor) -> (&'static str, u16) {
    match monitor {
        Monitor::Gain => ("gain", 0),
        Monitor::Oscilloscope => ("oscilloscope", 3),
        Monitor::Spectrograph => ("spectrograph", 3),
        Monitor::Tuner => ("tuner", 1),
    }
}

/// The cells a small node takes across, its title `title` cells wide: a
/// border and a pad each side of its widest part.
pub(crate) fn width(title: usize, caption: &str, body: &[Row], monitors: &[Monitor]) -> usize {
    let text = |n: usize| match n {
        0 => 0,
        n => n + 2,
    };
    let body = body.iter().map(Row::width);
    let gain = monitors.contains(&Monitor::Gain);
    let stack = monitors.iter().any(|&m| m != Monitor::Gain);
    let monitors = usize::from(gain) * GAIN_SMALL + usize::from(stack) * STACK;
    let parts = [
        text(title),
        text(caption.chars().count()),
        body.max().unwrap_or(0),
        monitors,
    ];
    parts.into_iter().max().unwrap_or(0) + 4
}

/// The rows a small node takes down: its borders around its stack, or its
/// lines, at least one.
pub(crate) fn height(body: &[Row], monitors: &[Monitor]) -> u16 {
    let stack: u16 = monitors.iter().map(|&m| word(m).1).sum();
    // the gain's name over at least two rows of bar
    let gain = if monitors.contains(&Monitor::Gain) {
        3
    } else {
        0
    };
    let lines = match monitors {
        [] => u16::try_from(body.len()).unwrap_or(u16::MAX),
        _ => stack.max(gain),
    };
    lines.max(1).saturating_add(2)
}

/// A node, drawn small in the tree or large when zoomed.
pub(crate) struct Node<'a> {
    pub(crate) title: &'a str,
    /// the border's style, which shows focus
    pub(crate) focus: Style,
    /// the label's style, which shows focus too
    pub(crate) label: Style,
    pub(crate) caption: &'a str,
    /// the lines a node without monitors shows
    pub(crate) body: &'a [Row],
    /// the monitors shown, in drawing order
    pub(crate) monitors: &'a [Monitor],
    /// each monitor's key, by `Monitor as usize`
    pub(crate) keys: &'a [Option<Key>; 4],
    /// how a key draws in its monitor's name
    pub(crate) badge: Style,
    pub(crate) tiny: &'a dyn Fn(Monitor) -> Tiny<'a>,
    /// percent of a large node's graphs the spectrograph takes
    pub(crate) spectrum: u16,
    pub(crate) large: bool,
    /// what the bottom border says at either end
    pub(crate) words: Option<&'a Words<'a>>,
    /// what the bottom border says dim at its right end, such as how many
    /// notes do not fit; empty for nothing, and left off when it cannot fit
    pub(crate) overflow: &'a str,
}

/// What a bottom border says at either end, one cell in from each corner,
/// each in full and as its key alone. Both full when they fit, else both
/// short, else neither.
pub(crate) struct Words<'a> {
    pub(crate) left: Option<[Line<'a>; 2]>,
    pub(crate) right: Option<[Line<'a>; 2]>,
}

impl Node<'_> {
    fn has(&self, monitor: Monitor) -> bool {
        self.monitors.contains(&monitor)
    }

    /// `monitor`'s name, its key in the badge style where it appears.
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

    fn draw_small(&self, area: Rect, inner: Rect, buf: &mut Buffer) {
        if let Some(y) = (area.height > 1).then(|| area.bottom() - 1) {
            let caption = match self.caption {
                "" => String::new(),
                caption => format!(" {caption} "),
            };
            buf.set_stringn(
                area.x + 1,
                y,
                caption,
                usize::from(inner.width),
                Style::new(),
            );
        }
        let mut stack = inner;
        if self.has(Monitor::Gain) {
            let [gain, rule, rest] = Layout::horizontal([
                Constraint::Length(4),
                Constraint::Length(1),
                Constraint::Min(0),
            ])
            .areas(inner);
            let [name, bar] =
                Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(gain);
            self.named(Monitor::Gain).render(name, buf);
            (self.tiny)(Monitor::Gain).render(bar, buf);
            for y in rule.top()..rule.bottom() {
                buf.set_stringn(rule.x, y, "│", 1, Style::new());
            }
            stack = rest;
        }
        // a pad inside each side
        let stack = Rect {
            x: stack.x.saturating_add(1).min(stack.right()),
            width: stack.width.saturating_sub(2),
            ..stack
        };
        for (y, row) in (stack.y..stack.bottom()).zip(self.body) {
            row.draw(stack.x, y, stack.width, buf);
        }
        let mut y = stack.y;
        for &monitor in self.monitors.iter().filter(|&&m| m != Monitor::Gain) {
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
            let graph = match monitor {
                Monitor::Tuner => {
                    let wide = u16::try_from(named.width()).unwrap_or(u16::MAX);
                    let [_, reading] =
                        Layout::horizontal([Constraint::Length(wide), Constraint::Min(0)])
                            .areas(part);
                    reading
                }
                _ => Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas::<2>(part)
                    [1],
            };
            named.render(part, buf);
            (self.tiny)(monitor).render(graph, buf);
        }
    }

    fn draw_large(&self, inner: Rect, buf: &mut Buffer) {
        let boxed = |monitor: Monitor, area: Rect, buf: &mut Buffer| {
            let mut title = self.named(monitor);
            title.spans.insert(0, Span::raw(" "));
            title.spans.push(Span::raw(" "));
            let block = Block::bordered().title(title);
            let inside = block.inner(area);
            block.render(area, buf);
            (self.tiny)(monitor).render(inside, buf);
        };
        let gain = if self.has(Monitor::Gain) { GAIN } else { 0 };
        let [left, rest] =
            Layout::horizontal([Constraint::Length(gain), Constraint::Min(0)]).areas(inner);
        if self.has(Monitor::Gain) {
            boxed(Monitor::Gain, left, buf);
        }
        let (scope, spectrum, tuner) = (
            self.has(Monitor::Oscilloscope),
            self.has(Monitor::Spectrograph),
            self.has(Monitor::Tuner),
        );
        // the tuner's one line takes a short box only under a graph
        let tuner_rows = match (tuner, scope || spectrum) {
            (false, _) => 0,
            (true, true) => TUNER,
            (true, false) => rest.height,
        };
        let share = match (scope, spectrum) {
            (true, true) => self.spectrum.min(100),
            (false, _) => 100,
            (true, false) => 0,
        };
        let [graphs, bottom] =
            Layout::vertical([Constraint::Min(0), Constraint::Length(tuner_rows)]).areas(rest);
        let [upper, lower] =
            Layout::vertical([Constraint::Percentage(100 - share), Constraint::Min(0)])
                .areas(graphs);
        if scope {
            boxed(Monitor::Oscilloscope, upper, buf);
        }
        if spectrum {
            boxed(Monitor::Spectrograph, lower, buf);
        }
        if tuner {
            boxed(Monitor::Tuner, bottom, buf);
        }
    }
}

impl Widget for Node<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.is_empty() {
            return;
        }
        let mut block = Block::bordered()
            .border_style(self.focus)
            .title(Line::styled(format!(" {} ", self.title), self.label));
        if self.large && !self.caption.is_empty() {
            block = block.title(Line::from(format!(" {} ", self.caption)).right_aligned());
        }
        let inner = block.inner(area);
        block.render(area, buf);
        match self.large {
            true => self.draw_large(inner, buf),
            false => self.draw_small(area, inner, buf),
        }
        let overflow = self.draw_overflow(area, buf);
        self.draw_words(area, overflow, buf);
    }
}

impl Node<'_> {
    /// The words at the bottom border's ends: a corner and a cell of border
    /// outside each, a cell between them, and on a small node past its
    /// caption.
    /// The overflow at the bottom border's right end, a corner and a cell of
    /// border on each side of it, clear of a small node's caption. The cells
    /// it takes, its border cell included; 0 when it is left off.
    fn draw_overflow(&self, area: Rect, buf: &mut Buffer) -> usize {
        let wide = match self.overflow.chars().count() {
            0 => return 0,
            n => n + 2,
        };
        if area.height < 2 || wide + 4 + self.caption_cells() > usize::from(area.width) {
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

    /// The cells a small node's caption takes on its bottom border.
    fn caption_cells(&self) -> usize {
        match (self.large, self.caption.chars().count()) {
            (true, _) | (_, 0) => 0,
            (false, n) => n + 2,
        }
    }

    fn draw_words(&self, area: Rect, overflow: usize, buf: &mut Buffer) {
        let Some(words) = self.words.filter(|_| area.height > 1) else {
            return;
        };
        let caption = self.caption_cells();
        let room = usize::from(area.width).saturating_sub(caption + overflow);
        let fits = |form: usize| {
            let width = |words: &Option<[Line; 2]>| words.as_ref().map(|w| w[form].width());
            match (width(&words.left), width(&words.right)) {
                (Some(left), Some(right)) => left + right + 5 <= room,
                (Some(one), None) | (None, Some(one)) => one + 4 <= room,
                (None, None) => false,
            }
        };
        let Some(form) = (0..2).find(|&form| fits(form)) else {
            return;
        };
        let y = area.bottom() - 1;
        if let Some(right) = &words.right {
            let right = &right[form];
            let at = right.width() + overflow;
            let x = area.right() - 2 - u16::try_from(at).unwrap_or(u16::MAX);
            put(buf, x, y, right);
        }
        if let Some(left) = &words.left {
            let x = area.x + 2 + u16::try_from(caption).unwrap_or(u16::MAX);
            put(buf, x, y, &left[form]);
        }
    }
}

/// `word` at `x`, `y`. The border under it may be coloured; only its dashes
/// take that.
fn put(buf: &mut Buffer, x: u16, y: u16, word: &Line) {
    let mut word = word.clone();
    for span in &mut word.spans {
        span.style.fg = span.style.fg.or(Some(Color::Reset));
    }
    let wide = u16::try_from(word.width()).unwrap_or(u16::MAX);
    buf.set_line(x, y, &word, wide);
}
