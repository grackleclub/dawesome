//! How a small node divides its inside: the peak down the left, the
//! other monitors stacked to its right, each named over its graph.

use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;

use super::word;
use crate::graph::Monitor;

/// One monitor of a small node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Slot {
    pub(super) monitor: Monitor,
    /// the cells its name takes; empty when it has none
    pub(super) title: Rect,
    /// under its name; a peak's is its bar
    pub(super) graph: Rect,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Small {
    pub(super) peak: Option<Slot>,
    /// the line between the peak and the stack
    pub(super) rule: Rect,
    /// the body's rows, one each from its top
    pub(super) rows: Rect,
    /// in drawing order; one that has no row left is not here, nor any
    /// after it
    pub(super) stack: Vec<Slot>,
}

/// `inner` divided between `monitors`.
pub(super) fn small(inner: Rect, monitors: &[Monitor]) -> Small {
    let mut small = Small::default();
    let mut stack = inner;
    if monitors.contains(&Monitor::Peak) {
        let [peak, rule, rest] = Layout::horizontal([
            Constraint::Length(4),
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .areas(inner);
        let [name, bar] = Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(peak);
        small.peak = Some(Slot {
            monitor: Monitor::Peak,
            title: title_at(name, Monitor::Peak),
            graph: bar,
        });
        small.rule = rule;
        stack = rest;
    }
    let stack = Rect {
        x: stack.x.saturating_add(1).min(stack.right()),
        width: stack.width.saturating_sub(2),
        ..stack
    };
    small.rows = stack;
    let mut y = stack.y;
    for &monitor in monitors.iter().filter(|&&m| m != Monitor::Peak) {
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
        let [_, graph] = Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(part);
        small.stack.push(Slot {
            monitor,
            title: title_at(part, monitor),
            graph,
        });
    }
    small
}

/// The cells `monitor`'s name takes on `area`'s top row.
fn title_at(area: Rect, monitor: Monitor) -> Rect {
    let wide = u16::try_from(Line::raw(word(monitor).0).width()).unwrap_or(u16::MAX);
    match area.is_empty() {
        true => Rect::default(),
        false => Rect::new(area.x, area.y, wide.min(area.width), 1),
    }
}
