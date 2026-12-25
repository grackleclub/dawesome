//! One node of the graph: small in the graph, large when zoomed. Either
//! clips what does not fit.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Widget};

use crate::graph::Monitor;
use crate::spec::Key;
use crate::view::look::own_ink;
use crate::view::monitor::Tinies;

mod border;
mod large;
mod row;
mod small;
#[cfg(test)]
mod tests;
mod title;

pub(crate) use row::Row;

use border::{border, tray, Border, Sizes};
use large::{large, Boxed};
use small::{small, Small};
use title::{title, Title};

/// Cells a small node's stack takes across.
const STACK: usize = 21;
const PEAK_SMALL: usize = 5;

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

/// A bottom border's words, each in full and as its key, by [`border::Form`].
/// Both full when they fit, else both short, else neither. Between them
/// sits the tray: the key of each hidden monitor, left off when it cannot
/// fit.
pub(crate) struct Words<'a> {
    pub(crate) left: Option<[Line<'a>; 2]>,
    pub(crate) right: Option<[Line<'a>; 2]>,
}

impl Words<'_> {
    fn sizes(&self) -> Sizes {
        let sizes =
            |word: &Option<[Line; 2]>| word.as_ref().map(|word| word.each_ref().map(Line::width));
        Sizes {
            left: sizes(&self.left),
            right: sizes(&self.right),
        }
    }
}

/// Where `monitor`'s key sits in its name, in bytes.
fn keyed(monitor: Monitor, keys: &[Option<Key>; Monitor::COUNT]) -> Option<usize> {
    match keys[monitor as usize] {
        Some(Key::Char(ch)) => word(monitor).0.find(ch),
        _ => None,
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

/// What a node shows inside its border.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Body {
    Small(Small),
    Large(Vec<Boxed>),
}

/// A node laid out in an area: every choice `draw` paints.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Laid<'a> {
    /// the sides not cut off
    borders: Borders,
    /// the cell marking a cut on the right
    mark: Option<(u16, u16)>,
    title: Title<'a>,
    body: Body,
    border: Border,
}

impl Laid<'_> {
    /// Each tray key's cell goes in `titles`, where its monitor's title
    /// would be.
    fn placed(&self) -> Placed {
        let mut titles = [Rect::default(); Monitor::COUNT];
        match &self.body {
            Body::Small(small) => {
                for slot in small.peak.iter().chain(&small.stack) {
                    titles[slot.monitor as usize] = slot.title;
                }
            }
            Body::Large(boxes) => {
                for boxed in boxes {
                    titles[boxed.monitor as usize] = boxed.title;
                }
            }
        }
        for slot in &self.border.keys {
            titles[slot.monitor as usize] = slot.at;
        }
        Placed {
            left: self.border.left,
            right: self.border.right,
            titles,
            mute: Rect::default(),
        }
    }
}

impl Cut {
    fn borders(self) -> Borders {
        let mut borders = Borders::ALL;
        if self.right {
            borders -= Borders::RIGHT;
        }
        if self.bottom {
            borders -= Borders::BOTTOM;
        }
        borders
    }

    /// The cell of `area` that marks a cut on the right.
    fn mark(self, area: Rect) -> Option<(u16, u16)> {
        (self.right && area.width > 1).then(|| (area.right() - 1, area.y))
    }
}

impl Widget for Node<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        self.draw(area, buf);
    }
}

impl Node<'_> {
    /// Everything `draw` paints in `area`, decided with nothing drawn.
    fn laid(&self, area: Rect) -> Laid<'_> {
        let borders = self.cut.borders();
        let inner = Block::new().borders(borders).inner(area);
        let body = match self.large {
            true => Body::Large(large(inner, self.monitors, self.spectrum)),
            false => Body::Small(small(inner, self.monitors)),
        };
        // the bottom border holds these, so a box cut there has none
        let border = match self.cut.bottom {
            true => Border::default(),
            false => border(
                area,
                self.words.map(Words::sizes),
                &tray(self.hidden, self.keys),
                self.overflow.chars().count(),
            ),
        };
        Laid {
            borders,
            mark: self.cut.mark(area),
            title: title(area, self.title, self.cap),
            body,
            border,
        }
    }

    /// Draw the node, and say where what names a key went.
    pub(crate) fn draw(&self, area: Rect, buf: &mut Buffer) -> Placed {
        let area = area.intersection(buf.area);
        if area.is_empty() {
            return Placed::default();
        }
        let laid = self.laid(area);
        let block = Block::new().borders(laid.borders).border_style(self.focus);
        block.render(area, buf);
        self.paint_title(&laid.title, buf);
        if let Some((x, y)) = laid.mark {
            buf.set_stringn(x, y, "›", 1, self.focus);
        }
        match &laid.body {
            Body::Small(small) => self.paint_small(small, buf),
            Body::Large(boxes) => self.paint_large(boxes, buf),
        }
        self.paint_border(&laid.border, buf);
        laid.placed()
    }

    fn named(&self, monitor: Monitor) -> Line<'static> {
        let (name, _) = word(monitor);
        match keyed(monitor, self.keys) {
            Some(i) => Line::from(vec![
                Span::raw(&name[..i]),
                Span::styled(&name[i..=i], self.badge),
                Span::raw(&name[i + 1..]),
            ]),
            None => Line::from(name),
        }
    }

    fn paint_title(&self, title: &Title, buf: &mut Buffer) {
        let Rect { mut x, y, .. } = title.at;
        let mut room = usize::from(title.at.width);
        for piece in [" ", title.head, title.mark, " "] {
            if room == 0 {
                break;
            }
            let (end, _) = buf.set_stringn(x, y, piece, room, self.label);
            room -= usize::from(end - x);
            x = end;
        }
    }

    fn paint_small(&self, small: &Small, buf: &mut Buffer) {
        let rule = small.rule;
        for y in rule.top()..rule.bottom() {
            buf.set_stringn(rule.x, y, "│", 1, Style::new());
        }
        let rows = small.rows;
        for (y, row) in (rows.y..rows.bottom()).zip(self.body) {
            row.draw(rows.x, y, rows.width, buf);
        }
        for slot in small.peak.iter().chain(&small.stack) {
            self.named(slot.monitor).render(slot.title, buf);
            self.tinies[slot.monitor as usize].render(slot.graph, buf);
        }
    }

    fn paint_large(&self, boxes: &[Boxed], buf: &mut Buffer) {
        for boxed in boxes {
            let mut title = self.named(boxed.monitor);
            title.spans.insert(0, Span::raw(" "));
            title.spans.push(Span::raw(" "));
            let block = Block::bordered().title(title);
            let inside = block.inner(boxed.area);
            block.render(boxed.area, buf);
            self.tinies[boxed.monitor as usize].render(inside, buf);
        }
    }

    fn paint_border(&self, border: &Border, buf: &mut Buffer) {
        if !border.note.is_empty() {
            let note = Line::from(Span::styled(
                format!(" {} ", self.overflow),
                Style::new().add_modifier(Modifier::DIM),
            ));
            put(buf, border.note, &note);
        }
        let (Some(words), Some(form)) = (self.words, border.form) else {
            return;
        };
        if let Some(right) = &words.right {
            put(buf, border.right, &right[form as usize]);
        }
        if let Some(left) = &words.left {
            put(buf, border.left, &left[form as usize]);
        }
        if border.tray.is_empty() {
            return;
        }
        let cells = border.tray.x..border.tray.right();
        let spans = cells.map(|x| match border.keys.iter().find(|slot| slot.at.x == x) {
            Some(slot) => Span::styled(slot.key.to_string(), self.badge),
            None => Span::raw(" "),
        });
        put(buf, border.tray, &Line::from_iter(spans));
    }
}

/// The border under `word` may be colored; only its dashes take that.
fn put(buf: &mut Buffer, at: Rect, word: &Line) {
    let mut word = word.clone();
    own_ink(&mut word.spans);
    buf.set_line(at.x, at.y, &word, at.width);
}
