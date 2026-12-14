//! The log pane's model: a tail of the newest events, and the session's
//! count of errors and warnings.

use std::collections::VecDeque;

use crate::log::queue::{Event, Queue};
use crate::spec::Severity;

/// The newest `rows` events at `least` and above, oldest first.
pub(super) struct Log {
    events: VecDeque<Event>,
    rows: usize,
    least: Severity,
    errors: u64,
    warnings: u64,
    /// lost to a full queue, as the queue last counted
    dropped: u64,
}

impl Log {
    pub(super) fn new(rows: usize, least: Severity) -> Self {
        Self {
            events: VecDeque::with_capacity(rows),
            rows,
            least,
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
        if self.events.len() == self.rows {
            self.events.pop_front();
        }
        self.events.push_back(event);
    }

    /// Take every event waiting in `queue`.
    pub(super) fn drain(&mut self, queue: &mut Queue) {
        for event in queue.drain() {
            self.push(event);
        }
        self.dropped = queue.dropped();
    }

    /// Oldest first.
    pub(super) fn shown(&self) -> impl ExactSizeIterator<Item = &Event> + '_ {
        self.events.iter()
    }

    /// Errors and warnings this session, shown or scrolled off.
    pub(super) fn counts(&self) -> (u64, u64) {
        (self.errors, self.warnings)
    }

    /// Events lost to a full queue before they could show.
    pub(super) fn lost(&self) -> u64 {
        self.dropped
    }
}

#[cfg(test)]
mod tests;
