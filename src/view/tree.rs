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
use crate::tree::{Column, Grid, Monitor, Topology};
use crate::view::look::Look;
use crate::view::monitor::Tiny;
use crate::view::node::{self, Node, Words};

#[cfg(test)]
mod tests;

/// The order a node's monitors draw in: the gain, then the stack.
const ORDER: [Monitor; 4] = [
    Monitor::Gain,
    Monitor::Oscilloscope,
    Monitor::Spectrograph,
    Monitor::Tuner,
];

/// The column bands, left to right.
const COLUMNS: [Column; 5] = [
    Column::In,
    Column::Voice,
    Column::Sum,
    Column::Mix,
    Column::Out,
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
    pub(crate) monitors: &'a dyn Fn(usize, Monitor) -> Tiny<'a>,
    pub(crate) look: &'a Look,
    /// each monitor's key, by `Monitor as usize`
    pub(crate) keys: &'a [Option<Key>; 4],
    /// per node, what its box's bottom border says; missing or empty for
    /// none
    pub(crate) captions: &'a [String],
    /// per node, the lines its box lists; missing or empty for none
    pub(crate) bodies: &'a [Vec<String>],
    /// what the focused node's bottom border says; `None` while focus is
    /// off the tree
    pub(crate) words: Option<&'a Words<'a>>,
    /// per node, whether it is muted
    pub(crate) muted: &'a [bool],
    /// the mute key's one-cell label; empty when it has none
    pub(crate) mute: &'a str,
}

/// What one node needs from the layout.
struct Part<'a> {
    column: usize,
    line: usize,
    label: Vec<char>,
    caption: &'a str,
    body: &'a [String],
    monitors: Vec<Monitor>,
}

impl Part<'_> {
    /// The box's width, borders included, its label cut to `cap`.
    fn wide(&self, cap: usize) -> usize {
        let title = truncated(&self.label, cap);
        node::width(&title, self.caption, self.body, &self.monitors)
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

impl Tree<'_> {
    /// Each node's box, in cells of `area`, as `render` places it there:
    /// what a click on the node lands on. A node clipped out of `area` has
    /// an empty one.
    pub(crate) fn areas(&self, area: Rect) -> Vec<Rect> {
        let parts = self.parts();
        let layout = self.layout(&parts, usize::from(area.width));
        parts
            .iter()
            .map(|part| {
                let (x, y) = spot(part, &layout);
                let wide = part.wide(layout.cap);
                let Some((cx, cy)) = cell(area, x, y) else {
                    return Rect::default();
                };
                let size = |n: usize| u16::try_from(n).unwrap_or(u16::MAX);
                Rect::new(cx, cy, size(wide), part.tall()).intersection(area)
            })
            .collect()
    }

    fn parts(&self) -> Vec<Part<'_>> {
        self.topology
            .nodes
            .iter()
            .enumerate()
            .map(|(i, node)| {
                let column = COLUMNS.iter().position(|&c| c == node.column).unwrap_or(0);
                let shown = self.shown.get(i).copied().unwrap_or_default();
                let monitors = monitors(node, shown);
                Part {
                    column,
                    line: self.grid.line(i),
                    label: node.label.chars().collect(),
                    caption: self.captions.get(i).map_or("", String::as_str),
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
        let longest = parts.iter().map(|p| p.label.len()).max().unwrap_or(0);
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

/// `label` cut to `cap` cells, ending in `…` when cut.
fn truncated(label: &[char], cap: usize) -> String {
    if label.len() <= cap {
        return label.iter().collect();
    }
    let mut cut: String = label[..cap.saturating_sub(1)].iter().collect();
    cut.push('…');
    cut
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

impl Widget for Tree<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.is_empty() {
            return;
        }
        let parts = self.parts();
        let width = usize::from(area.width);
        let layout = self.layout(&parts, width);

        self.wire(buf, area, &parts, &layout);

        let shortcut = match self.mode {
            Mode::Navigate => Style::new().fg(self.look.shortcut),
            Mode::Instrument => Style::new().fg(self.look.dim),
        };
        for number in 1..=9 {
            if let Some(voice) = self.grid.row_voice(number) {
                let y = layout.rows[parts[voice].line];
                put(buf, area, 0, y, &format!("{number:>2}"), shortcut);
            }
        }

        let badge = match self.mode {
            Mode::Navigate => Style::new().fg(self.look.shortcut),
            Mode::Instrument => Style::new(),
        };
        for (i, part) in parts.iter().enumerate() {
            let (x, y) = spot(part, &layout);
            let Some((cx, cy)) = cell(area, x, y) else {
                continue;
            };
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
            let wide = u16::try_from(part.wide(layout.cap)).unwrap_or(u16::MAX);
            let tiny = |monitor| (self.monitors)(i, monitor);
            Node {
                title: &truncated(&part.label, layout.cap),
                focus,
                label,
                caption: part.caption,
                body: part.body,
                monitors: &part.monitors,
                keys: self.keys,
                badge,
                tiny: &tiny,
                spectrum: 0,
                large: false,
                words: self.words.filter(|_| i == self.focus),
            }
            .render(Rect::new(cx, cy, wide, part.tall()).intersection(area), buf);
        }
        self.mark_mutes(buf, area, &parts, &layout, badge);
    }
}

/// How a mutable node's exit shows its mute key: red while muted, in
/// `focused` while it has focus, else not at all.
pub(crate) fn mute_style(muted: bool, focused: Option<Style>, look: &Look) -> Option<Style> {
    match muted {
        true => Some(Style::new().fg(look.error)),
        false => focused,
    }
}

/// `sides` as a muted edge draws them: dashed where it runs straight.
fn dashed(sides: u8) -> char {
    match sides {
        s if s & (UP | DOWN) == 0 => '╌',
        s if s & (LEFT | RIGHT) == 0 => '╎',
        s => glyph(s),
    }
}

impl Tree<'_> {
    fn muted(&self, node: usize) -> bool {
        self.muted.get(node).copied().unwrap_or(false)
    }

    /// The mute key at each mutable node's exit, on its right border where
    /// its edge leaves, or halfway down without one.
    fn mark_mutes(
        &self,
        buf: &mut Buffer,
        area: Rect,
        parts: &[Part],
        layout: &Layout,
        badge: Style,
    ) {
        if self.mute.is_empty() {
            return;
        }
        for (i, part) in parts.iter().enumerate() {
            if !self.topology.nodes[i].role.mutable() {
                continue;
            }
            let focused = (i == self.focus && self.words.is_some()).then_some(badge);
            let Some(style) = mute_style(self.muted(i), focused, self.look) else {
                continue;
            };
            let (x, y) = spot(part, layout);
            let x = x + part.wide(layout.cap) - 1;
            let leaves = self.topology.edges.iter().any(|edge| edge.from == i);
            let y = match leaves {
                true => y + 1,
                false => y + usize::from(part.tall()) / 2,
            };
            put(buf, area, x, y, self.mute, style);
        }
    }

    fn wire(&self, buf: &mut Buffer, area: Rect, parts: &[Part], layout: &Layout) {
        let mut wires = Wires::new(layout.width, layout.height);
        // a muted node's edges, dim and dashed where no live edge runs
        let mut quiet = Wires::new(layout.width, layout.height);
        let mut arrows = Vec::new();
        for edge in &self.topology.edges {
            let muted = self.muted(edge.from);
            let wires = match muted {
                true => &mut quiet,
                false => &mut wires,
            };
            let (from, to) = (&parts[edge.from], &parts[edge.to]);
            // edges run along each box's row of names
            let (fy, ty) = (layout.rows[from.line] + 1, layout.rows[to.line] + 1);
            let start = layout.bands[from.column] + from.wide(layout.cap) + 1;
            let (target, gap) = (layout.bands[to.column], layout.gaps[to.column]);
            let arrow = target.saturating_sub(2);
            let bend = match gap {
                BENT => target - gap + 3,
                _ => target.saturating_sub(gap) + 1,
            };
            if fy == ty {
                wires.across(start, arrow, fy);
            } else {
                wires.across(start, bend, fy);
                wires.down(bend, fy, ty);
                wires.across(bend, arrow, ty);
            }
            arrows.push((muted, arrow, ty));
        }
        let dim = Style::new().fg(self.look.dim);
        for (i, (&live, &muted)) in wires.sides.iter().zip(&quiet.sides).enumerate() {
            let (x, y) = (i % layout.width, i / layout.width);
            match (live, muted) {
                (0, 0) => {}
                (0, muted) => put(buf, area, x, y, &dashed(muted).to_string(), dim),
                (live, muted) => put(
                    buf,
                    area,
                    x,
                    y,
                    &glyph(live | muted).to_string(),
                    Style::new(),
                ),
            }
        }
        // muted first, so a live edge's arrow on the same cell wins
        arrows.sort_by_key(|&(muted, ..)| !muted);
        for (muted, x, y) in arrows {
            let style = if muted { dim } else { Style::new() };
            put(buf, area, x, y, "▶", style);
        }
    }
}
