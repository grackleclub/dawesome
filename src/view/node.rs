//! One node of the tree, drawn to fit its area at one of two sizes.
//!
//! Small: a box titled with the node's label. Inside, the gain's name over a bar down the left, then a stack
//! of the rest: the oscilloscope's name over two rows of its graph, the
//! spectrograph's the same, and the tuner's name beside its reading. A
//! node without monitors lists its own lines. It is as tall as what it
//! shows. Large, when zoomed: each monitor in its own titled box, the
//! gain down the left edge and the rest stacked in the same order. Either
//! clips what does not fit.

use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Widget};

use crate::spec::Key;
use crate::tree::Monitor;
use crate::view::look::own_ink;
use crate::view::monitor::Tinies;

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
pub(crate) fn width(title: usize, body: &[Row], monitors: &[Monitor]) -> usize {
    let text = |n: usize| match n {
        0 => 0,
        n => n + 2,
    };
    let body = body.iter().map(Row::width);
    let gain = monitors.contains(&Monitor::Gain);
    let stack = monitors.iter().any(|&m| m != Monitor::Gain);
    let monitors = usize::from(gain) * GAIN_SMALL + usize::from(stack) * STACK;
    let parts = [text(title), body.max().unwrap_or(0), monitors];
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
    /// the most cells `title` draws: past it, cut to one fewer and `…`
    pub(crate) cap: usize,
    /// the border's style, which shows focus
    pub(crate) focus: Style,
    /// the label's style, which shows focus too
    pub(crate) label: Style,
    /// the lines a node without monitors shows
    pub(crate) body: &'a [Row],
    /// the monitors shown, in drawing order
    pub(crate) monitors: &'a [Monitor],
    /// each monitor's key, by `Monitor as usize`
    pub(crate) keys: &'a [Option<Key>; 4],
    /// how a key draws in its monitor's name
    pub(crate) badge: Style,
    /// what each monitor draws, by `Monitor as usize`
    pub(crate) tinies: &'a Tinies<'a>,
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

    fn draw_small(&self, inner: Rect, buf: &mut Buffer) {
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
            self.tinies[Monitor::Gain as usize].render(bar, buf);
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
            self.tinies[monitor as usize].render(graph, buf);
        }
    }

    /// Each monitor in its own titled box; where each title went, by
    /// `Monitor as usize`, empty for one not shown.
    fn draw_large(&self, inner: Rect, buf: &mut Buffer) -> [Rect; 4] {
        let mut titles = [Rect::default(); 4];
        let mut boxed = |monitor: Monitor, area: Rect, buf: &mut Buffer| {
            let mut title = self.named(monitor);
            title.spans.insert(0, Span::raw(" "));
            title.spans.push(Span::raw(" "));
            // between the box's corners, as the block draws it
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
        titles
    }
}

/// Where a node drew what names a key, each empty when not drawn: its
/// bottom border's words, and a large node's monitor titles by
/// `Monitor as usize`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Placed {
    pub(crate) left: Rect,
    pub(crate) right: Rect,
    pub(crate) titles: [Rect; 4],
}

impl Widget for Node<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        self.draw(area, buf);
    }
}

impl Node<'_> {
    /// Draw the node in `area`, and say where what names a key went.
    pub(crate) fn draw(&self, area: Rect, buf: &mut Buffer) -> Placed {
        let mut placed = Placed::default();
        let area = area.intersection(buf.area);
        if area.is_empty() {
            return placed;
        }
        let block = Block::bordered().border_style(self.focus);
        let inner = block.inner(area);
        block.render(area, buf);
        self.draw_title(area, buf);
        match self.large {
            true => placed.titles = self.draw_large(inner, buf),
            false => self.draw_small(inner, buf),
        }
        let overflow = self.draw_overflow(area, buf);
        (placed.left, placed.right) = self.draw_words(area, overflow, buf);
        placed
    }

    /// ` title `, cut to `cap`, on the top border between its corners.
    fn draw_title(&self, area: Rect, buf: &mut Buffer) {
        let title = self.title;
        // more than `cap` chars: keep one fewer, then the cut mark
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

    /// The overflow at the bottom border's right end, a corner and a cell of
    /// border on each side of it. The cells it takes, its border cell
    /// included; 0 when it is left off.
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

    /// The words at the bottom border's ends: a corner and a cell of border
    /// outside each, and a cell between them.
    /// Where the left word and the right one went, each empty when left
    /// off.
    fn draw_words(&self, area: Rect, overflow: usize, buf: &mut Buffer) -> (Rect, Rect) {
        let none = (Rect::default(), Rect::default());
        let Some(words) = self.words.filter(|_| area.height > 1) else {
            return none;
        };
        let room = usize::from(area.width).saturating_sub(overflow);
        let fits = |form: usize| {
            let width = |words: &Option<[Line; 2]>| words.as_ref().map(|w| w[form].width());
            match (width(&words.left), width(&words.right)) {
                (Some(left), Some(right)) => left + right + 5 <= room,
                (Some(one), None) | (None, Some(one)) => one + 4 <= room,
                (None, None) => false,
            }
        };
        let Some(form) = (0..2).find(|&form| fits(form)) else {
            return none;
        };
        let y = area.bottom() - 1;
        let (mut left_at, mut right_at) = none;
        if let Some(right) = &words.right {
            let right = &right[form];
            let at = right.width() + overflow;
            let x = area.right() - 2 - u16::try_from(at).unwrap_or(u16::MAX);
            right_at = put(buf, x, y, right);
        }
        if let Some(left) = &words.left {
            left_at = put(buf, area.x + 2, y, &left[form]);
        }
        (left_at, right_at)
    }
}

/// `word` at `x`, `y`. The border under it may be coloured; only its dashes
/// take that.
/// The cells it took.
fn put(buf: &mut Buffer, x: u16, y: u16, word: &Line) -> Rect {
    let mut word = word.clone();
    own_ink(&mut word.spans);
    let wide = u16::try_from(word.width()).unwrap_or(u16::MAX);
    let (end, _) = buf.set_line(x, y, &word, wide);
    Rect::new(x, y, end.saturating_sub(x), 1)
}
