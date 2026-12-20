//! The tree: a scene's signal path drawn left to right in five column
//! bands. Each node is a box four rows tall, its label on the top border
//! and its tiny monitors on the two rows inside.
//!
//! When the area is too narrow, labels truncate first, down to three
//! cells, then nodes collapse their monitors to letters, widest first, then
//! the edges' bends tighten. Whatever still does not fit is clipped.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

use crate::session::Mode;
use crate::tree::{Column, Grid, Monitor, Topology};
use crate::view::look::Look;
use crate::view::monitor::{fits, letter, Tiny};

#[cfg(test)]
mod tests;

/// The order a node's monitors draw in, left to right.
const ORDER: [Monitor; 4] = [
    Monitor::Scope,
    Monitor::Spectrum,
    Monitor::Tuner,
    Monitor::Gain,
];

const COLUMNS: [(Column, &str); 5] = [
    (Column::In, "in"),
    (Column::Voice, "voice"),
    (Column::Sum, "sum"),
    (Column::Mix, "mix"),
    (Column::Out, "out"),
];

/// The row number's two cells and a space.
const MARGIN: usize = 3;
/// ` ─▶ `: an edge that stays on its line.
const STRAIGHT: usize = 4;
/// ` ──┬─▶ `: a gap where edges bend between lines.
const BENT: usize = 7;
/// Labels never truncate below this many cells.
const LABEL_MIN: usize = 3;
/// A node's rows: its box's borders and two rows inside.
const TALL: usize = 4;
/// The rows inside a node's box, where its monitors draw.
const INNER: u16 = 2;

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
    pub(crate) floors: &'a [(u16, u16); 4],
    pub(crate) look: &'a Look,
    /// per node, what its box's bottom border says; missing or empty for
    /// none
    pub(crate) captions: &'a [String],
}

/// What one node needs from the layout.
struct Part {
    column: usize,
    line: usize,
    label: Vec<char>,
    /// cells its caption takes
    caption: usize,
    monitors: Vec<Monitor>,
    /// the width of the monitors at their floors, with their letters
    full: usize,
}

impl Part {
    fn strip(&self, collapsed: bool) -> usize {
        match (self.monitors.is_empty(), collapsed) {
            (true, _) => 0,
            // `·o·g·`
            (false, true) => 2 * self.monitors.len() + 1,
            (false, false) => self.full,
        }
    }

    /// The box's width, borders included.
    fn wide(&self, collapsed: bool, cap: usize) -> usize {
        let inside = self.label.len().min(cap).max(self.caption);
        inside.max(self.strip(collapsed)) + 2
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
    collapsed: Vec<bool>,
    /// the label row of each drawn line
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
            .enumerate()
            .map(|(i, part)| {
                let (x, y) = spot(part, &layout);
                let wide = part.wide(layout.collapsed[i], layout.cap);
                let Some((cx, cy)) = cell(area, x, y) else {
                    return Rect::default();
                };
                let size = |n: usize| u16::try_from(n).unwrap_or(u16::MAX);
                Rect::new(cx, cy, size(wide), size(TALL)).intersection(area)
            })
            .collect()
    }

    fn parts(&self) -> Vec<Part> {
        self.topology
            .nodes
            .iter()
            .enumerate()
            .map(|(i, node)| {
                let column = COLUMNS
                    .iter()
                    .position(|&(c, _)| c == node.column)
                    .unwrap_or(0);
                let shown = self.shown.get(i).copied().unwrap_or_default();
                let monitors: Vec<Monitor> = match node.stream {
                    Some(_) => ORDER.into_iter().filter(|&m| shown[m as usize]).collect(),
                    None => Vec::new(),
                };
                // each after its letter, a space between them
                let width = monitors
                    .iter()
                    .map(|&m| usize::from(self.floors[m as usize].0) + 1)
                    .sum::<usize>()
                    + monitors.len().saturating_sub(1);
                Part {
                    column,
                    line: self.grid.line(i),
                    label: node.label.chars().collect(),
                    caption: self.caption(i).chars().count(),
                    monitors,
                    full: width,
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
        let mut widest: Vec<usize> = (0..parts.len())
            .filter(|&i| !parts[i].monitors.is_empty())
            .collect();
        widest.sort_by_key(|&i| core::cmp::Reverse(parts[i].full));

        let mut stages: Vec<(Vec<bool>, bool)> = (0..=widest.len())
            .map(|k| {
                let mut collapsed = vec![false; parts.len()];
                for &i in &widest[..k] {
                    collapsed[i] = true;
                }
                (collapsed, false)
            })
            .collect();
        let all = stages.last().map(|(c, _)| c.clone()).unwrap_or_default();
        stages.push((all, true));

        let caps = || (LABEL_MIN..=longest.max(LABEL_MIN)).rev();
        let chosen = stages.iter().find_map(|(collapsed, tight)| {
            caps().find_map(|cap| {
                let layout = place(parts, bent, collapsed, *tight, cap);
                (layout.width <= width).then_some(layout)
            })
        });
        chosen.unwrap_or_else(|| {
            let (collapsed, tight) = stages.last().expect("stages has a last");
            place(parts, bent, collapsed, *tight, LABEL_MIN)
        })
    }
}

/// Lay the bands and lines out for one choice of collapse, gap, and cap.
fn place(parts: &[Part], bent: [bool; 5], collapsed: &[bool], tight: bool, cap: usize) -> Layout {
    // an empty band keeps room for its name, so the header always shows
    // all five columns
    let mut widths: [usize; 5] = core::array::from_fn(|c| {
        if parts.iter().any(|p| p.column == c) {
            0
        } else {
            COLUMNS[c].1.len()
        }
    });
    for (i, part) in parts.iter().enumerate() {
        widths[part.column] = widths[part.column].max(part.wide(collapsed[i], cap));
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
    // the header takes the first row
    let rows: Vec<usize> = (0..lines).map(|line| 1 + line * TALL).collect();
    Layout {
        bands,
        gaps,
        cap,
        collapsed: collapsed.to_vec(),
        rows,
        width: x,
        height: 1 + lines * TALL,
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

/// A node's box `wide` cells across from `(x, y)`, clipped to `area`.
fn frame(buf: &mut Buffer, area: Rect, (x, y): (usize, usize), wide: usize) {
    let across = "─".repeat(wide.saturating_sub(2));
    put(buf, area, x, y, &format!("┌{across}┐"), Style::new());
    for row in y + 1..y + TALL - 1 {
        put(buf, area, x, row, "│", Style::new());
        put(buf, area, x + wide - 1, row, "│", Style::new());
    }
    put(
        buf,
        area,
        x,
        y + TALL - 1,
        &format!("└{across}┘"),
        Style::new(),
    );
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

        for (c, &(_, name)) in COLUMNS.iter().enumerate() {
            let x = layout.bands[c];
            let next = layout.bands.get(c + 1).copied().unwrap_or(width);
            let room = next.saturating_sub(x + 1).max(1);
            let name: String = name.chars().take(room).collect();
            put(buf, area, x, 0, &name, Style::new());
        }

        self.wire(buf, area, &parts, &layout);

        let shortcut = match self.mode {
            Mode::Normal => Style::new().fg(self.look.shortcut),
            Mode::Instrument => Style::new().fg(self.look.dim),
        };
        for number in 1..=9 {
            if let Some(voice) = self.grid.row_voice(number) {
                let y = layout.rows[parts[voice].line] + 1;
                put(buf, area, 0, y, &format!("{number:>2}"), shortcut);
            }
        }

        for (i, part) in parts.iter().enumerate() {
            let (x, y) = spot(part, &layout);
            let style = match (i == self.focus, self.mode) {
                (false, _) => Style::new(),
                (true, Mode::Normal) => Style::new().reversed().fg(self.look.normal),
                (true, Mode::Instrument) => Style::new().reversed().fg(self.look.instrument),
            };
            let collapsed = layout.collapsed[i];
            frame(buf, area, (x, y), part.wide(collapsed, layout.cap));
            put(
                buf,
                area,
                x + 1,
                y,
                &truncated(&part.label, layout.cap),
                style,
            );
            put(
                buf,
                area,
                x + 1,
                y + TALL - 1,
                self.caption(i),
                Style::new(),
            );
            self.strip(buf, area, i, part, (x + 1, y + 1), collapsed);
        }
    }
}

impl Tree<'_> {
    fn caption(&self, node: usize) -> &str {
        self.captions.get(node).map_or("", String::as_str)
    }

    fn wire(&self, buf: &mut Buffer, area: Rect, parts: &[Part], layout: &Layout) {
        let mut wires = Wires::new(layout.width, layout.height);
        let mut marks = Vec::new();
        for edge in &self.topology.edges {
            let (from, to) = (&parts[edge.from], &parts[edge.to]);
            // edges run along each box's first row inside
            let (fy, ty) = (layout.rows[from.line] + 1, layout.rows[to.line] + 1);
            let wide = from.wide(layout.collapsed[edge.from], layout.cap);
            let start = layout.bands[from.column] + wide + 1;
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
                put(buf, area, x, y, &glyph(sides).to_string(), Style::new());
            }
        }
        for (x, y, mark) in marks {
            put(buf, area, x, y, &mark.to_string(), Style::new());
        }
    }

    /// A node's monitors inside its box: each at its floor after its
    /// letter, or `·o·g·`.
    fn strip(
        &self,
        buf: &mut Buffer,
        area: Rect,
        node: usize,
        part: &Part,
        (x, y): (usize, usize),
        collapsed: bool,
    ) {
        if part.monitors.is_empty() {
            return;
        }
        let badge = match self.mode {
            Mode::Normal => Style::new().fg(self.look.shortcut),
            Mode::Instrument => Style::new(),
        };
        if collapsed {
            let dot = Style::new().fg(self.look.dim);
            put(buf, area, x, y, "·", dot);
            for (k, &monitor) in part.monitors.iter().enumerate() {
                let at = x + 1 + 2 * k;
                put(buf, area, at, y, letter(monitor), badge);
                put(buf, area, at + 1, y, "·", dot);
            }
            return;
        }
        let mut at = x;
        for &monitor in &part.monitors {
            let (w, h) = self.floors[monitor as usize];
            put(buf, area, at, y, letter(monitor), badge);
            // a clipped area collapses the drawing to the letter just put
            if let Some((cx, cy)) = cell(area, at + 1, y) {
                let rect = Rect::new(cx, cy, w, h.min(INNER)).intersection(area);
                if fits(monitor, rect, self.floors) {
                    (self.monitors)(node, monitor).render(rect, buf);
                }
            }
            at += usize::from(w) + 2;
        }
    }
}
