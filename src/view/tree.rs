//! The tree: a scene's signal path drawn left to right in five column
//! bands, each node a small [`Node`] as tall as the monitors it shows, and
//! each line as tall as its tallest node.
//!
//! When the area is too narrow, labels truncate, down to three cells, then
//! the edges' bends tighten, as far as that makes the tree fit. A tree that
//! cannot fit keeps its labels whole and is clipped.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

use crate::session::Mode;
use crate::spec::Key;
use crate::tree::{Grid, Monitor, Topology};
use crate::view::look::Look;
use crate::view::monitor::Tinies;
use crate::view::node::{self, Node, Placed, Row, Words};

#[cfg(test)]
mod tests;

/// The order a node's monitors draw in: the gain, then the stack.
const ORDER: [Monitor; 4] = [
    Monitor::Gain,
    Monitor::Oscilloscope,
    Monitor::Spectrograph,
    Monitor::Tuner,
];

/// The row number's two cells and a space.
const MARGIN: usize = 3;
/// ` ─▶ `: an edge that stays on its line.
const STRAIGHT: usize = 4;
/// ` ──┬─▶ `: a gap where edges bend between lines.
const BENT: usize = 7;
/// Labels never truncate below this many cells.
const LABEL_MIN: usize = 3;

/// A node's edge out of each side of a cell.
const LEFT: u8 = 1;
const RIGHT: u8 = 2;
const UP: u8 = 4;
const DOWN: u8 = 8;

/// The tree widget: draws `topology` as `grid` places it.
pub(crate) struct Tree<'a> {
    pub(crate) topology: &'a Topology,
    pub(crate) grid: &'a Grid,
    pub(crate) focus: usize,
    pub(crate) mode: Mode,
    /// per node, indexed by `Monitor as usize`
    pub(crate) shown: &'a [[bool; 4]],
    /// per node, one each, what each of its monitors draws
    pub(crate) monitors: &'a [Tinies<'a>],
    pub(crate) look: &'a Look,
    /// each monitor's key, by `Monitor as usize`
    pub(crate) keys: &'a [Option<Key>; 4],
    /// per node, the lines its box lists; missing or empty for none
    pub(crate) bodies: &'a [Vec<Row>],
    /// per node, what its bottom border says dim at its right end; missing
    /// or empty for none
    pub(crate) overflows: &'a [String],
    /// what the focused node's bottom border says; `None` while focus is
    /// off the tree
    pub(crate) words: Option<&'a Words<'a>>,
}

/// What one node needs from the layout.
struct Part<'a> {
    column: usize,
    line: usize,
    label: &'a str,
    /// `label`'s length in chars
    chars: usize,
    body: &'a [Row],
    monitors: Vec<Monitor>,
}

impl Part<'_> {
    /// The box's width, borders included, its label cut to `cap`.
    fn wide(&self, cap: usize) -> usize {
        node::width(cells(self.chars, cap), self.body, &self.monitors)
    }

    /// The box's height, borders included.
    fn tall(&self) -> u16 {
        node::height(self.body, &self.monitors)
    }
}

/// Where everything sits, in cells from the area's corner.
struct Layout {
    /// each column band's left edge
    bands: [usize; 5],
    /// the gap before each column
    gaps: [usize; 5],
    /// the longest a label draws
    cap: usize,
    /// the top row of each drawn line
    rows: Vec<usize>,
    width: usize,
    height: usize,
}

/// The tree laid out in one area, once a frame: what both the hit areas
/// and the drawing read.
pub(crate) struct Laid<'a> {
    area: Rect,
    parts: Vec<Part<'a>>,
    layout: Layout,
    /// each node's box width, borders included, unclipped
    wides: Vec<usize>,
    /// each node's box in cells of `area`; empty when clipped out of it
    boxes: Vec<Rect>,
}

impl Laid<'_> {
    /// Each node's box, in cells of the area, as the tree draws it there:
    /// what a click on the node lands on. A node clipped out of the area has
    /// an empty one.
    pub(crate) fn areas(&self) -> &[Rect] {
        &self.boxes
    }
}

impl<'a> Tree<'a> {
    /// The tree laid out in `area`.
    pub(crate) fn laid(&self, area: Rect) -> Laid<'a> {
        let parts = self.parts();
        let layout = self.layout(&parts, usize::from(area.width));
        let wides: Vec<usize> = parts.iter().map(|part| part.wide(layout.cap)).collect();
        let boxes = parts
            .iter()
            .zip(&wides)
            .map(|(part, &wide)| {
                let (x, y) = spot(part, &layout);
                let Some((cx, cy)) = cell(area, x, y) else {
                    return Rect::default();
                };
                let size = u16::try_from(wide).unwrap_or(u16::MAX);
                Rect::new(cx, cy, size, part.tall()).intersection(area)
            })
            .collect();
        Laid {
            area,
            parts,
            layout,
            wides,
            boxes,
        }
    }

    fn parts(&self) -> Vec<Part<'a>> {
        self.topology
            .nodes
            .iter()
            .enumerate()
            .map(|(i, node)| {
                let column = node.column as usize;
                let shown = self.shown.get(i).copied().unwrap_or_default();
                let monitors = monitors(node, shown);
                Part {
                    column,
                    line: self.grid.line(i),
                    label: &node.label,
                    chars: node.label.chars().count(),
                    body: self.bodies.get(i).map_or(&[], Vec::as_slice),
                    monitors,
                }
            })
            .collect()
    }

    /// Whether any edge into each column bends between lines.
    fn bent(&self, parts: &[Part]) -> [bool; 5] {
        let mut bent = [false; 5];
        for edge in &self.topology.edges {
            let (from, to) = (&parts[edge.from], &parts[edge.to]);
            if from.line != to.line {
                bent[to.column] = true;
            }
        }
        bent
    }

    /// The widest layout that fits `width`, by the order in the module doc.
    fn layout(&self, parts: &[Part], width: usize) -> Layout {
        let bent = self.bent(parts);
        let longest = parts.iter().map(|p| p.chars).max().unwrap_or(0);
        let caps = || (LABEL_MIN..=longest.max(LABEL_MIN)).rev();
        let chosen = [false, true].into_iter().find_map(|tight| {
            caps().find_map(|cap| {
                let layout = place(parts, bent, tight, cap);
                (layout.width <= width).then_some(layout)
            })
        });
        // a cut label that still does not fit only hides its name
        chosen.unwrap_or_else(|| place(parts, bent, true, longest))
    }
}

/// Lay the bands and lines out for one choice of gap and cap.
fn place(parts: &[Part], bent: [bool; 5], tight: bool, cap: usize) -> Layout {
    // an empty band takes only the gaps either side of it
    let mut widths = [0; 5];
    for part in parts {
        widths[part.column] = widths[part.column].max(part.wide(cap));
    }
    let mut bands = [0; 5];
    let mut gaps = [0; 5];
    let mut x = MARGIN;
    for c in 0..5 {
        if c > 0 {
            gaps[c] = if bent[c] && !tight { BENT } else { STRAIGHT };
            x += gaps[c];
        }
        bands[c] = x;
        x += widths[c];
    }

    let lines = parts.iter().map(|p| p.line + 1).max().unwrap_or(0);
    let mut talls = vec![0; lines];
    for part in parts {
        talls[part.line] = talls[part.line].max(usize::from(part.tall()));
    }
    let mut rows = Vec::with_capacity(lines);
    let mut y = 0;
    for tall in talls {
        rows.push(y);
        y += tall;
    }
    Layout {
        bands,
        gaps,
        cap,
        rows,
        width: x,
        height: y,
    }
}

/// The monitors `node` draws of those `shown`, in drawing order: none
/// without a tap.
pub(crate) fn monitors(node: &crate::tree::Node, shown: [bool; 4]) -> Vec<Monitor> {
    match node.stream {
        Some(_) => ORDER.into_iter().filter(|&m| shown[m as usize]).collect(),
        None => Vec::new(),
    }
}

/// Where a node's box starts, in cells from the area's corner.
fn spot(part: &Part, layout: &Layout) -> (usize, usize) {
    (layout.bands[part.column], layout.rows[part.line])
}

/// The cells a `chars` long label draws across cut to `cap`, as a node
/// cuts its title: whole when it fits, else one fewer and `…`.
fn cells(chars: usize, cap: usize) -> usize {
    match chars {
        chars if chars <= cap => chars,
        _ => cap.max(1),
    }
}

/// The box-drawing character joining a cell's `sides`.
fn glyph(sides: u8) -> char {
    match sides {
        0 => ' ',
        s if s == UP | DOWN || s == UP || s == DOWN => '│',
        s if s == LEFT | DOWN => '┐',
        s if s == RIGHT | DOWN => '┌',
        s if s == LEFT | UP => '┘',
        s if s == RIGHT | UP => '└',
        s if s == LEFT | RIGHT | DOWN => '┬',
        s if s == LEFT | RIGHT | UP => '┴',
        s if s == UP | DOWN | RIGHT => '├',
        s if s == UP | DOWN | LEFT => '┤',
        s if s == LEFT | RIGHT | UP | DOWN => '┼',
        _ => '─',
    }
}

/// The edges, as the sides each cell joins, over the whole laid-out tree.
struct Wires {
    width: usize,
    sides: Vec<u8>,
}

impl Wires {
    fn new(width: usize, height: usize) -> Wires {
        Wires {
            width,
            sides: vec![0; width * height],
        }
    }

    fn join(&mut self, x: usize, y: usize, side: u8) {
        if let Some(cell) = self.sides.get_mut(y * self.width + x) {
            *cell |= side;
        }
    }

    fn across(&mut self, from: usize, to: usize, y: usize) {
        for x in from..=to {
            if x > from {
                self.join(x, y, LEFT);
            }
            if x < to {
                self.join(x, y, RIGHT);
            }
        }
    }

    fn down(&mut self, x: usize, from: usize, to: usize) {
        let (top, bottom) = (from.min(to), from.max(to));
        for y in top..=bottom {
            if y > top {
                self.join(x, y, UP);
            }
            if y < bottom {
                self.join(x, y, DOWN);
            }
        }
    }
}

/// The cell `x` across and `y` down from `area`'s corner, if inside it.
fn cell(area: Rect, x: usize, y: usize) -> Option<(u16, u16)> {
    let x = u16::try_from(x).ok().filter(|&x| x < area.width)?;
    let y = u16::try_from(y).ok().filter(|&y| y < area.height)?;
    Some((area.x + x, area.y + y))
}

/// Draw `text` at a cell from `area`'s corner, clipped to `area`.
fn put(buf: &mut Buffer, area: Rect, x: usize, y: usize, text: &str, style: Style) {
    if let Some((cx, cy)) = cell(area, x, y) {
        let room = usize::from(area.right() - cx);
        buf.set_stringn(cx, cy, text, room, style);
    }
}

/// Each voice row's number as the margin draws it.
const NUMBERS: [&str; 9] = [" 1", " 2", " 3", " 4", " 5", " 6", " 7", " 8", " 9"];

impl Widget for Tree<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let laid = self.laid(area);
        self.draw(&laid, buf);
    }
}

impl Tree<'_> {
    /// Draw the tree as `laid` placed it, and say where the focused node
    /// drew what names a key.
    pub(crate) fn draw(&self, laid: &Laid, buf: &mut Buffer) -> Placed {
        let Laid {
            area,
            ref parts,
            ref layout,
            ref wides,
            ref boxes,
        } = *laid;
        let mut placed = Placed::default();
        if area.is_empty() {
            return placed;
        }
        self.wire(buf, area, parts, layout, wides);

        let shortcut = match self.mode {
            Mode::Navigate => Style::new().fg(self.look.shortcut),
            Mode::Instrument => Style::new().fg(self.look.dim),
        };
        for (number, text) in (1..=9).zip(NUMBERS) {
            if let Some(voice) = self.grid.row_voice(number) {
                let y = layout.rows[parts[voice].line];
                put(buf, area, 0, y, text, shortcut);
            }
        }

        let badge = self.look.key(self.mode);
        for (i, (part, &at)) in parts.iter().zip(boxes).enumerate() {
            if at.is_empty() {
                continue;
            }
            let focus = match (i == self.focus, self.mode) {
                (false, _) => Style::new(),
                (true, Mode::Navigate) => Style::new().fg(self.look.navigate),
                (true, Mode::Instrument) => Style::new().fg(self.look.instrument),
            };
            // focused, the label reverses in the border's colour
            let label = match i == self.focus {
                true => focus.reversed(),
                false => Style::new(),
            };
            let drawn = Node {
                title: part.label,
                cap: layout.cap,
                focus,
                label,
                body: part.body,
                monitors: &part.monitors,
                keys: self.keys,
                badge,
                tinies: &self.monitors[i],
                spectrum: 0,
                large: false,
                words: self.words.filter(|_| i == self.focus),
                overflow: self.overflows.get(i).map_or("", String::as_str),
            }
            .draw(at, buf);
            if i == self.focus {
                placed = drawn;
            }
        }
        placed
    }

    fn wire(&self, buf: &mut Buffer, area: Rect, parts: &[Part], layout: &Layout, wides: &[usize]) {
        let mut wires = Wires::new(layout.width, layout.height);
        let mut marks = Vec::new();
        for edge in &self.topology.edges {
            let (from, to) = (&parts[edge.from], &parts[edge.to]);
            // edges run along each box's row of names
            let (fy, ty) = (layout.rows[from.line] + 1, layout.rows[to.line] + 1);
            let start = layout.bands[from.column] + wides[edge.from] + 1;
            let (target, gap) = (layout.bands[to.column], layout.gaps[to.column]);
            let arrow = target.saturating_sub(2);
            let bend = match gap {
                BENT => target - gap + 3,
                _ => target.saturating_sub(gap) + 1,
            };
            let end = if fy == ty {
                wires.across(start, arrow, fy);
                arrow
            } else {
                wires.across(start, bend, fy);
                wires.down(bend, fy, ty);
                wires.across(bend, arrow, ty);
                bend
            };
            marks.push((arrow, ty, '▶'));
            let middle = start.midpoint(end);
            if edge.muted && middle < end {
                marks.push((middle, fy, 'x'));
            }
        }
        for (i, &sides) in wires.sides.iter().enumerate() {
            if sides != 0 {
                let (x, y) = (i % layout.width, i / layout.width);
                put(
                    buf,
                    area,
                    x,
                    y,
                    glyph(sides).encode_utf8(&mut [0; 4]),
                    Style::new(),
                );
            }
        }
        for (x, y, mark) in marks {
            put(buf, area, x, y, mark.encode_utf8(&mut [0; 4]), Style::new());
        }
    }
}
