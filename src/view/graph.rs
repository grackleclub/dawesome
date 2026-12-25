//! The graph: a scene's signal path left to right in five column bands.
//!
//! An empty band takes only its gaps. Sources stack by their own heights
//! with a blank row between, and a row is as tall as its tallest node.
//!
//! Too narrow, labels truncate down to three cells, then bends tighten. A
//! graph that still cannot fit keeps its labels whole and is clipped; a box
//! cut by the edge is drawn open there, a cut on the right marked `›`.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::Widget;

use crate::graph::{Column, Grid, Monitor, Topology};
use crate::session::Mode;
use crate::spec::Key;
use crate::view::look::Look;
use crate::view::monitor::Tinies;
use crate::view::node::{self, Cut, Node, Placed, Row, Words};

mod route;
#[cfg(test)]
mod tests;

pub(crate) use route::Route;

const ORDER: [Monitor; Monitor::COUNT] = [
    Monitor::Peak,
    Monitor::Oscilloscope,
    Monitor::Spectrum,
    Monitor::PeakHistory,
    Monitor::Tuner,
];

/// The row number's two cells and a space.
const MARGIN: usize = 3;
/// ` ─▶ `
const STRAIGHT: usize = 4;
/// ` ──┬─▶ `
const BENT: usize = 7;
/// ` ─┬▶ `: a stub to the bus still shows a muted edge
const TIGHT: usize = 5;
const LABEL_MIN: usize = 3;

const LEFT: u8 = 1;
const RIGHT: u8 = 2;
const UP: u8 = 4;
const DOWN: u8 = 8;

/// Draws `topology` as `grid` places it.
pub(crate) struct Graph<'a> {
    pub(crate) topology: &'a Topology,
    pub(crate) grid: &'a Grid,
    /// the focused node, its whole border in the mode's color and its label
    /// reversed in it; `None` while focus is off the graph
    pub(crate) focus: Option<usize>,
    pub(crate) mode: Mode,
    /// per node, by `Monitor as usize`
    pub(crate) shown: &'a [[bool; Monitor::COUNT]],
    pub(crate) monitors: &'a [Tinies<'a>],
    pub(crate) look: &'a Look,
    /// by `Monitor as usize`
    pub(crate) keys: &'a [Option<Key>; Monitor::COUNT],
    pub(crate) bodies: &'a [Vec<Row>],
    pub(crate) overflows: &'a [String],
    /// `None` while focus is off the graph
    pub(crate) words: Option<&'a Words<'a>>,
    pub(crate) muted: &'a [bool],
    /// one cell; empty when unbound
    pub(crate) mute: &'a str,
}

struct Part<'a> {
    column: usize,
    line: usize,
    label: &'a str,
    /// in chars
    chars: usize,
    body: &'a [Row],
    monitors: Vec<Monitor>,
    /// what a tap could show and does not; empty without a tap
    hidden: Vec<Monitor>,
    tapped: bool,
    /// nothing shares its lines, so it may run on under the next column
    alone: bool,
    /// lines it covers, from `line` down
    span: usize,
}

impl Part<'_> {
    /// Borders included.
    fn wide(&self, cap: usize) -> usize {
        let wide = node::width(cells(self.chars, cap), self.body, &self.monitors);
        match self.tapped {
            true => wide.max(node::TRAY),
            false => wide,
        }
    }

    /// Borders included.
    fn tall(&self) -> u16 {
        node::height(self.body, &self.monitors)
    }
}

/// In cells from the area's corner.
struct Layout {
    bands: [usize; 5],
    gaps: [usize; 5],
    cap: usize,
    rows: Vec<usize>,
    width: usize,
    height: usize,
}

/// The graph laid out once a frame, read by both the hit areas and the
/// drawing.
pub(crate) struct Laid<'a> {
    area: Rect,
    parts: Vec<Part<'a>>,
    layout: Layout,
    /// borders included, unclipped
    wides: Vec<usize>,
    /// empty when clipped out
    boxes: Vec<Rect>,
    routes: Vec<Route>,
    /// each mutable node's mute mark, in cells from the area's corner
    marks: Vec<Option<(usize, usize)>>,
}

impl Laid<'_> {
    /// Each node's box as drawn; empty when clipped out.
    pub(crate) fn areas(&self) -> &[Rect] {
        &self.boxes
    }

    /// Each edge's path, in the topology's order.
    pub(crate) fn routes(&self) -> &[Route] {
        &self.routes
    }

    /// Where `node`'s mute mark goes, in cells from the area's corner;
    /// `None` for a node mute does not act on.
    pub(crate) fn mark(&self, node: usize) -> Option<(usize, usize)> {
        self.marks.get(node).copied().flatten()
    }

    /// The sides of `node`'s box the area's edge cuts off.
    fn cut(&self, node: usize) -> Cut {
        let at = self.boxes[node];
        Cut {
            right: usize::from(at.width) < self.wides[node],
            bottom: at.height < self.parts[node].tall(),
        }
    }
}

impl<'a> Graph<'a> {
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
        let edges: Vec<(usize, usize)> = (self.topology.edges.iter())
            .map(|edge| (edge.from, edge.to))
            .collect();
        let routes = route::routes(&edges, &parts, &layout, &wides, |node| self.muted(node));
        let marks = (parts.iter().enumerate())
            .map(|(i, part)| {
                let leaves = edges.iter().any(|&(from, _)| from == i);
                (self.topology.nodes[i].role.mutable())
                    .then(|| route::mark(part, &layout, wides[i], leaves))
            })
            .collect();
        Laid {
            area,
            parts,
            layout,
            wides,
            boxes,
            routes,
            marks,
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
                    hidden: hidden(node, shown),
                    tapped: node.stream.is_some(),
                    alone: self.grid.alone(i),
                    span: self.grid.span(i),
                }
            })
            .collect()
    }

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

fn place(parts: &[Part], bent: [bool; 5], tight: bool, cap: usize) -> Layout {
    // an empty band takes only the gaps either side of it
    let mut widths = [0; 5];
    for part in parts.iter().filter(|part| !part.alone) {
        widths[part.column] = widths[part.column].max(part.wide(cap));
    }
    let mut bands = [0; 5];
    let mut gaps = [0; 5];
    let mut x = MARGIN;
    for c in 0..5 {
        if c > 0 {
            gaps[c] = match (bent[c], tight) {
                (false, _) => STRAIGHT,
                (true, false) => BENT,
                (true, true) => TIGHT,
            };
            x += gaps[c];
        }
        bands[c] = x;
        if c == Column::Voice as usize {
            // the voices' band ends past a source that runs on under it
            let reach = (parts.iter().filter(|part| part.alone))
                .map(|part| bands[part.column] + part.wide(cap))
                .max()
                .unwrap_or(0);
            widths[c] = widths[c].max(reach.saturating_sub(x));
        }
        x += widths[c];
    }

    let lines = parts.iter().map(|p| p.line + 1).max().unwrap_or(0);
    // sources stack by their own heights, a blank row between two; a node
    // across a row's lines adds what it still lacks to the last of them
    let source = |part: &&Part| part.column == Column::In as usize;
    let below = |line| {
        parts
            .iter()
            .filter(source)
            .any(|part| part.line == line + 1)
    };
    let mut talls = vec![0; lines];
    for part in parts.iter().filter(source) {
        let tall = usize::from(part.tall()) + usize::from(below(part.line));
        talls[part.line] = talls[part.line].max(tall);
    }
    for part in parts.iter().filter(|part| !source(part)) {
        let last = (part.line + part.span.max(1)).min(lines) - 1;
        let covered: usize = talls[part.line..=last].iter().sum();
        talls[last] += usize::from(part.tall()).saturating_sub(covered);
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

/// The monitors `node` could draw and does not, in drawing order: none
/// without a tap.
pub(crate) fn hidden(node: &crate::graph::Node, shown: [bool; Monitor::COUNT]) -> Vec<Monitor> {
    match node.stream {
        Some(_) => ORDER.into_iter().filter(|&m| !shown[m as usize]).collect(),
        None => Vec::new(),
    }
}

/// The monitors `node` draws, in drawing order: none without a tap.
pub(crate) fn monitors(node: &crate::graph::Node, shown: [bool; Monitor::COUNT]) -> Vec<Monitor> {
    match node.stream {
        Some(_) => ORDER.into_iter().filter(|&m| shown[m as usize]).collect(),
        None => Vec::new(),
    }
}

fn spot(part: &Part, layout: &Layout) -> (usize, usize) {
    (layout.bands[part.column], layout.rows[part.line])
}

/// Cells a `chars` long label takes cut to `cap`.
fn cells(chars: usize, cap: usize) -> usize {
    match chars {
        chars if chars <= cap => chars,
        _ => cap.max(1),
    }
}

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

fn cell(area: Rect, x: usize, y: usize) -> Option<(u16, u16)> {
    let x = u16::try_from(x).ok().filter(|&x| x < area.width)?;
    let y = u16::try_from(y).ok().filter(|&y| y < area.height)?;
    Some((area.x + x, area.y + y))
}

fn put(buf: &mut Buffer, area: Rect, x: usize, y: usize, text: &str, style: Style) {
    if let Some((cx, cy)) = cell(area, x, y) {
        let room = usize::from(area.right() - cx);
        buf.set_stringn(cx, cy, text, room, style);
    }
}

const NUMBERS: [&str; 9] = [" 1", " 2", " 3", " 4", " 5", " 6", " 7", " 8", " 9"];

/// The mute key's style: the error color while muted, else `focused`.
pub(crate) fn mute_style(muted: bool, focused: Option<Style>, look: &Look) -> Option<Style> {
    match muted {
        true => Some(match focused {
            Some(_) => crate::view::look::shortcut(look.color.log_error),
            None => Style::new().fg(look.color.log_error),
        }),
        false => focused,
    }
}

/// A muted edge's glyph, dashed where it runs straight.
fn dashed(sides: u8) -> char {
    match sides {
        s if s & (UP | DOWN) == 0 => '╌',
        s if s & (LEFT | RIGHT) == 0 => '╎',
        s => glyph(s),
    }
}

impl Widget for Graph<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let laid = self.laid(area);
        self.draw(&laid, buf);
    }
}

impl Graph<'_> {
    /// Draw the graph as `laid` placed it, and say where the focused node
    /// drew what names a key.
    pub(crate) fn draw(&self, laid: &Laid, buf: &mut Buffer) -> Placed {
        let Laid {
            area,
            ref parts,
            ref layout,
            ref boxes,
            ..
        } = *laid;
        let mut placed = Placed::default();
        if area.is_empty() {
            return placed;
        }
        self.wire(buf, laid);

        let shortcut = match self.mode {
            Mode::Navigate => self.look.key(Mode::Navigate),
            Mode::Instrument => Style::new().fg(self.look.color.graph_inactive),
        };
        for (number, text) in (1..=9).zip(NUMBERS) {
            if let Some(node) = self.grid.row(number) {
                let y = layout.rows[parts[node].line];
                put(buf, area, 0, y, text, shortcut);
            }
        }

        for (i, (part, &at)) in parts.iter().zip(boxes).enumerate() {
            if at.is_empty() {
                continue;
            }
            let focused = self.focus == Some(i);
            let focus = match (focused, self.mode) {
                (false, _) => Style::new(),
                (true, Mode::Navigate) => Style::new().fg(self.look.color.navigate),
                (true, Mode::Instrument) => Style::new().fg(self.look.color.instrument),
            };
            let label = match focused {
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
                hidden: &part.hidden,
                keys: self.keys,
                // a monitor key acts only on the focused node
                badge: match focused {
                    true => self.look.key(self.mode),
                    false => Style::new(),
                },
                tinies: &self.monitors[i],
                spectrum: 0,
                large: false,
                cut: laid.cut(i),
                words: self.words.filter(|_| focused),
                overflow: self.overflows.get(i).map_or("", String::as_str),
            }
            .draw(at, buf);
            if focused {
                placed = drawn;
            }
        }
        placed.mute = self.mark_mutes(buf, laid);
        placed
    }

    fn muted(&self, node: usize) -> bool {
        self.muted.get(node).copied().unwrap_or(false)
    }

    /// Draws each mute mark that shows. Says where the focused node's
    /// went.
    fn mark_mutes(&self, buf: &mut Buffer, laid: &Laid) -> Rect {
        let area = laid.area;
        let mut at = Rect::default();
        if self.mute.is_empty() {
            return at;
        }
        for i in 0..laid.parts.len() {
            let Some((x, y)) = laid.mark(i) else {
                continue;
            };
            let focused = self.focus == Some(i) && self.words.is_some();
            let badge = focused.then(|| self.look.key(self.mode));
            let Some(style) = mute_style(self.muted(i), badge, self.look) else {
                continue;
            };
            put(buf, area, x, y, self.mute, style);
            if focused {
                if let Some((x, y)) = cell(area, x, y) {
                    at = Rect::new(x, y, 1, 1).intersection(area);
                }
            }
        }
        at
    }

    /// Where each row number drew, by number from 1; empty for a row
    /// without one.
    pub(crate) fn numbers(&self, laid: &Laid) -> [Rect; 9] {
        let mut at = [Rect::default(); 9];
        for (number, slot) in (1..=9).zip(&mut at) {
            if let Some(node) = self.grid.row(number) {
                let y = laid.layout.rows[laid.parts[node].line];
                if let Some((x, y)) = cell(laid.area, 0, y) {
                    *slot = Rect::new(x, y, 2, 1).intersection(laid.area);
                }
            }
        }
        at
    }

    /// Draws each route: live ones joined where they meet, muted ones
    /// dashed where no live one runs.
    fn wire(&self, buf: &mut Buffer, laid: &Laid) {
        let (area, layout) = (laid.area, &laid.layout);
        let mut wires = Wires::new(layout.width, layout.height);
        let mut quiet = Wires::new(layout.width, layout.height);
        let mut arrows = Vec::new();
        for route in laid.routes() {
            let wires = match route.muted {
                true => &mut quiet,
                false => &mut wires,
            };
            match route.bend {
                None => wires.across(route.start, route.arrow, route.leave),
                Some(bend) => {
                    wires.across(route.start, bend, route.leave);
                    wires.down(bend, route.leave, route.arrive);
                    wires.across(bend, route.arrow, route.arrive);
                }
            }
            arrows.push((route.muted, route.arrow, route.arrive));
        }
        let dim = Style::new().fg(self.look.color.graph_inactive);
        let lit = Style::new().fg(self.look.color.graph_live);
        for (i, (&live, &muted)) in wires.sides.iter().zip(&quiet.sides).enumerate() {
            let (x, y) = (i % layout.width, i / layout.width);
            let (glyph, style) = match (live, muted) {
                (0, 0) => continue,
                (0, muted) => (dashed(muted), dim),
                (live, muted) => (glyph(live | muted), lit),
            };
            put(buf, area, x, y, glyph.encode_utf8(&mut [0; 4]), style);
        }
        // muted first, so a live edge's arrow on the same cell wins
        arrows.sort_by_key(|&(muted, ..)| !muted);
        for (muted, x, y) in arrows {
            let style = if muted { dim } else { lit };
            put(buf, area, x, y, "▶", style);
        }
    }
}
