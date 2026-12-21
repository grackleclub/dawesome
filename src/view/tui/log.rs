//! The log pane's model: the newest events kept to scroll back through,
//! where the view sits among them, and the session's count of errors and
//! warnings.

use std::collections::VecDeque;

use crate::log::queue::{Event, Queue};
use crate::spec::Severity;

/// The newest `history` events at `least` and above, oldest first, seen
/// `rows` at a time from `level` up.
pub(super) struct Log {
    events: VecDeque<Event>,
    history: usize,
    rows: usize,
    least: Severity,
    level: Severity,
    /// events below the view; 0 follows the newest
    newer: usize,
    errors: u64,
    warnings: u64,
    /// lost to a full queue, as the queue last counted
    dropped: u64,
}

impl Log {
    pub(super) fn new(rows: usize, history: usize, least: Severity) -> Self {
        Self {
            events: VecDeque::new(),
            history: history.max(rows),
            rows,
            least,
            level: least,
            newer: 0,
            errors: 0,
            warnings: 0,
            dropped: 0,
        }
    }

    pub(super) fn push(&mut self, event: Event) {
        if event.severity < self.least {
            return;
        }
        match event.severity {
            Severity::Error => self.errors += 1,
            Severity::Warn => self.warnings += 1,
            _ => {}
        }
        if self.events.len() == self.history {
            self.events.pop_front();
        }
        let shown = event.severity >= self.level;
        self.events.push_back(event);
        // a held view stays on the same events
        if self.newer > 0 && shown {
            self.newer = (self.newer + 1).min(self.deepest());
        }
    }

    /// Take every event waiting in `queue`, each shown to `seen` first.
    pub(super) fn drain(&mut self, queue: &mut Queue, mut seen: impl FnMut(&Event)) {
        for event in queue.drain() {
            seen(&event);
            self.push(event);
        }
        self.dropped = queue.dropped();
    }

    /// Move the view `lines` toward older events, or newer when negative;
    /// reaching the newest follows again.
    pub(super) fn scroll(&mut self, lines: i64) {
        let deepest = self.deepest();
        self.newer = match usize::try_from(lines.unsigned_abs()) {
            Ok(by) if lines >= 0 => self.newer.saturating_add(by).min(deepest),
            Ok(by) => self.newer.saturating_sub(by),
            Err(_) if lines >= 0 => deepest,
            Err(_) => 0,
        };
    }

    /// Show events from `level` up; a new level follows the newest.
    pub(super) fn show(&mut self, level: Severity) {
        if level != self.level {
            self.level = level;
            self.newer = 0;
        }
    }

    /// Back to the newest event, following again.
    pub(super) fn follow(&mut self) {
        self.newer = 0;
    }

    /// Events below the view, waiting; 0 while following.
    pub(super) fn newer(&self) -> usize {
        self.newer
    }

    /// What the view shows, oldest first: up to `rows` events.
    pub(super) fn shown(&self) -> Vec<&Event> {
        let mut shown: Vec<_> = self.kept().rev().skip(self.newer).take(self.rows).collect();
        shown.reverse();
        shown
    }

    /// The events at the shown level and above, oldest first.
    fn kept(&self) -> impl DoubleEndedIterator<Item = &Event> + '_ {
        self.events
            .iter()
            .filter(|event| event.severity >= self.level)
    }

    /// The least severe level shown.
    pub(super) fn level(&self) -> Severity {
        self.level
    }

    /// Errors and warnings this session, shown or not.
    pub(super) fn counts(&self) -> (u64, u64) {
        (self.errors, self.warnings)
    }

    /// Events lost to a full queue before they could show.
    pub(super) fn lost(&self) -> u64 {
        self.dropped
    }

    /// The furthest the view can sit from the newest: a full view of the
    /// oldest.
    fn deepest(&self) -> usize {
        self.kept().count().saturating_sub(self.rows)
    }
}

#[cfg(test)]
mod tests;
