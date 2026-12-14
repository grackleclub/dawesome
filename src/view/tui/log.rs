//! The log pane's model: which events it shows, and for how long.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::log::queue::{Event, Queue};
use crate::spec::Severity;

/// Events kept for the pane: error and warn until dismissed, info and debug
/// until they fade, nothing below `least`.
pub(super) struct Log {
    events: VecDeque<Event>,
    capacity: usize,
    fade: Duration,
    least: Severity,
    /// pushed out by newer events before they faded or were dismissed
    evicted: u64,
    /// lost to a full queue, as the queue last counted
    dropped: u64,
}

impl Log {
    /// Keeps up to `capacity` events; info and debug stay for `fade`.
    pub(super) fn new(capacity: usize, fade: Duration, least: Severity) -> Self {
        Self {
            events: VecDeque::with_capacity(capacity),
            capacity,
            fade,
            least,
            evicted: 0,
            dropped: 0,
        }
    }

    pub(super) fn push(&mut self, event: Event) {
        if event.severity < self.least {
            return;
        }
        if self.events.len() == self.capacity && self.events.pop_front().is_some() {
            self.evicted += 1;
        }
        self.events.push_back(event);
    }

    /// Take every event waiting in `queue`, then forget those faded by
    /// `now`.
    pub(super) fn drain(&mut self, queue: &mut Queue, now: Instant) {
        for event in queue.drain() {
            self.push(event);
        }
        self.dropped = queue.dropped();
        let fade = self.fade;
        self.events.retain(|event| stays(event, now, fade));
    }

    /// Clear every error and warning.
    pub(super) fn dismiss(&mut self) {
        self.events.retain(|event| event.severity < Severity::Warn);
    }

    /// What shows at `now`, oldest first.
    pub(super) fn shown(&self, now: Instant) -> impl DoubleEndedIterator<Item = &Event> + '_ {
        self.events
            .iter()
            .filter(move |event| stays(event, now, self.fade))
    }

    /// Events lost before they could show: to a full queue, or pushed out
    /// of the pane's own.
    pub(super) fn lost(&self) -> u64 {
        self.dropped + self.evicted
    }
}

fn stays(event: &Event, now: Instant, fade: Duration) -> bool {
    event.severity >= Severity::Warn || now.saturating_duration_since(event.at) < fade
}

#[cfg(test)]
mod tests;
