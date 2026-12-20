//! One node of the tree, drawn to fit its area at one of two sizes.
//!
//! Small, five rows: a box titled with the node's label, a row of
//! monitor names over two rows of their graphs, or the node's own lines,
//! and a caption on the bottom border. Large, any taller area: each
//! monitor in its own titled box, the gain down the left edge, the
//! oscilloscope beside the tuner over the spectrograph, and the caption on
//! the top border. Either clips what does not fit.

use ratatui::buffer::Buffer;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Widget};

use crate::spec::Key;
use crate::tree::Monitor;
use crate::view::monitor::Tiny;

#[cfg(test)]
mod tests;

/// The rows of a small node: its borders, a row of names, two of graphs.
pub(crate) const SMALL: u16 = 5;
/// Cells between two monitors in a small node.
const GAP: usize = 2;
/// The gain's width in a large node, borders included.
const GAIN: u16 = 8;
/// The tuner's width in a large node, borders included.
const TUNER: u16 = 15;

/// What a monitor is called, and the cells it takes in a small node.
fn word(monitor: Monitor) -> (&'static str, usize) {
    match monitor {
        Monitor::Gain => ("gain", 4),
        Monitor::Scope => ("oscilloscope", 20),
        Monitor::Spectrum => ("spectrograph", 20),
        Monitor::Tuner => ("tuner", 6),
    }
}

/// The cells a small node takes across: a border and a pad each side of
/// its widest part.
pub(crate) fn width(title: &str, caption: &str, body: &[String], monitors: &[Monitor]) -> usize {
    let text = |s: &str| match s.chars().count() {
        0 => 0,
        n => n + 2,
    };
    let body = body.iter().map(|line| line.chars().count());
    let monitors = monitors.iter().map(|&m| word(m).1 + GAP).sum::<usize>();
    let parts = [
        text(title),
        text(caption),
        body.max().unwrap_or(0),
        monitors.saturating_sub(GAP),
    ];
    parts.into_iter().max().unwrap_or(0) + 4
}

/// A node, drawn small in an area `SMALL` rows tall or less, large in any
/// taller.
pub(crate) struct Node<'a> {
    pub(crate) title: &'a str,
    /// the title's style, which shows focus
    pub(crate) focus: Style,
    pub(crate) caption: &'a str,
    /// the lines a node without monitors shows
    pub(crate) body: &'a [String],
    /// the monitors shown, in drawing order
    pub(crate) monitors: &'a [Monitor],
    /// each monitor's key, by `Monitor as usize`
    pub(crate) keys: &'a [Option<Key>; 4],
    /// how a key draws in its monitor's name
    pub(crate) badge: Style,
    pub(crate) tiny: &'a dyn Fn(Monitor) -> Tiny<'a>,
    /// percent of a large node's height the spectrograph takes
    pub(crate) spectrum: u16,
}

impl Node<'_> {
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

    fn small(&self, area: Rect, inner: Rect, buf: &mut Buffer) {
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
        // a pad inside each border
        let inner = Rect {
            x: inner.x + 1,
            width: inner.width.saturating_sub(2),
            ..inner
        };
        for (y, line) in (inner.y..inner.bottom()).zip(self.body) {
            buf.set_stringn(inner.x, y, line, usize::from(inner.width), Style::new());
        }
        let mut x = inner.x;
        for &monitor in self.monitors {
            if x >= inner.right() {
                break;
            }
            let width = u16::try_from(word(monitor).1).unwrap_or(u16::MAX);
            let column = Rect { x, width, ..inner }.intersection(inner);
            let [name, graph] =
                Layout::vertical([Constraint::Length(1), Constraint::Length(2)]).areas(column);
            self.named(monitor).render(name, buf);
            (self.tiny)(monitor).render(graph, buf);
            x = x.saturating_add(width + GAP as u16);
        }
    }

    fn large(&self, inner: Rect, buf: &mut Buffer) {
        let has = |monitor| self.monitors.contains(&monitor);
        let boxed = |monitor: Monitor, area: Rect, buf: &mut Buffer| {
            let mut title = self.named(monitor);
            title.spans.insert(0, Span::raw(" "));
            title.spans.push(Span::raw(" "));
            let block = Block::bordered().title(title);
            let inside = block.inner(area);
            block.render(area, buf);
            (self.tiny)(monitor).render(inside, buf);
        };
        let gain = if has(Monitor::Gain) { GAIN } else { 0 };
        let [left, rest] =
            Layout::horizontal([Constraint::Length(gain), Constraint::Min(0)]).areas(inner);
        if has(Monitor::Gain) {
            boxed(Monitor::Gain, left, buf);
        }
        let (top, spectrum) = (
            has(Monitor::Scope) || has(Monitor::Tuner),
            has(Monitor::Spectrum),
        );
        let share = match (top, spectrum) {
            (true, true) => self.spectrum.min(100),
            (false, _) => 100,
            (true, false) => 0,
        };
        let [upper, lower] =
            Layout::vertical([Constraint::Percentage(100 - share), Constraint::Min(0)]).areas(rest);
        if spectrum {
            boxed(Monitor::Spectrum, lower, buf);
        }
        let tuner = if has(Monitor::Tuner) { TUNER } else { 0 };
        let tuner = if has(Monitor::Scope) {
            tuner
        } else {
            upper.width
        };
        let [scope, right] =
            Layout::horizontal([Constraint::Min(0), Constraint::Length(tuner)]).areas(upper);
        if has(Monitor::Scope) {
            boxed(Monitor::Scope, scope, buf);
        }
        if has(Monitor::Tuner) {
            boxed(Monitor::Tuner, right, buf);
        }
    }
}

impl Widget for Node<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.is_empty() {
            return;
        }
        let large = area.height > SMALL;
        let mut block =
            Block::bordered().title(Line::styled(format!(" {} ", self.title), self.focus));
        if large && !self.caption.is_empty() {
            block = block.title(Line::from(format!(" {} ", self.caption)).right_aligned());
        }
        let inner = block.inner(area);
        block.render(area, buf);
        match large {
            true => self.large(inner, buf),
            false => self.small(area, inner, buf),
        }
    }
}
