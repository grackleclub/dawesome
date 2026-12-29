//! How a large node divides its inside: each monitor in its own titled
//! box, the peak down the left, the oscilloscope over the spectrum over a
//! short peak history over a short tuner.

use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;

use super::word;
use crate::graph::Monitor;

/// Borders included.
pub(super) const PEAK: u16 = 8;
/// Borders included: the notes over the meter.
pub(super) const TUNER: u16 = 4;
/// Borders included.
pub(super) const HISTORY: u16 = 4;

/// One monitor's box in a large node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Boxed {
    pub(super) monitor: Monitor,
    /// borders included
    pub(super) area: Rect,
    /// its name and a space either side, on the top border; empty when
    /// the box has no room for it
    pub(super) title: Rect,
}

/// `inner` divided between `monitors`, the spectrum taking `spectrum`
/// percent of what it shares with the oscilloscope.
pub(super) fn large(inner: Rect, monitors: &[Monitor], spectrum: u16) -> Vec<Boxed> {
    let has = |monitor: Monitor| monitors.contains(&monitor);
    let peak = if has(Monitor::Peak) { PEAK } else { 0 };
    let [left, rest] =
        Layout::horizontal([Constraint::Length(peak), Constraint::Min(0)]).areas(inner);
    let (scope, spectral, history, tuner) = (
        has(Monitor::Oscilloscope),
        has(Monitor::Spectrum),
        has(Monitor::PeakHistory),
        has(Monitor::Tuner),
    );
    // the tuner takes a short box only under another monitor
    let tuner_rows = match (tuner, scope || spectral || history) {
        (false, _) => 0,
        (true, true) => TUNER,
        (true, false) => rest.height,
    };
    // the history takes a short box under a graph, else what is left
    let history_rows = match (history, scope || spectral) {
        (false, _) => 0,
        (true, true) => HISTORY,
        (true, false) => rest.height.saturating_sub(tuner_rows),
    };
    let share = match (scope, spectral) {
        (true, true) => spectrum.min(100),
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
        Layout::vertical([Constraint::Percentage(100 - share), Constraint::Min(0)]).areas(graphs);
    [
        (Monitor::Peak, left),
        (Monitor::Oscilloscope, upper),
        (Monitor::Spectrum, lower),
        (Monitor::PeakHistory, middle),
        (Monitor::Tuner, bottom),
    ]
    .into_iter()
    .filter(|&(monitor, _)| has(monitor))
    .map(|(monitor, area)| Boxed {
        monitor,
        area,
        title: title_at(area, monitor),
    })
    .collect()
}

fn title_at(area: Rect, monitor: Monitor) -> Rect {
    let wide = u16::try_from(Line::raw(word(monitor).0).width() + 2).unwrap_or(u16::MAX);
    let room = area.width.saturating_sub(2);
    match area.height > 0 && room > 0 {
        true => Rect::new(area.x + 1, area.y, wide.min(room), 1),
        false => Rect::default(),
    }
}
