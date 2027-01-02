//! When a demoted callback may be promoted again: after a clean stretch at
//! normal priority that doubles with each demotion, until the run's cap.

use std::time::{Duration, Instant};

use super::super::device::Stats;
use super::{events, Request};

/// The helper's view of the run's demotions.
#[derive(Default)]
pub(super) struct Recovery {
    /// demotions acted on
    seen: u64,
    /// when the current clean stretch began; None when none is running
    since: Option<Instant>,
    capped: bool,
}

impl Recovery {
    /// Whether a clean stretch is running, so the helper must wake to end
    /// it.
    pub(super) fn pending(&self) -> bool {
        self.since.is_some()
    }

    /// Takes in demotions since the last look, each restarting the
    /// stretch.
    pub(super) fn observe(&mut self, stats: &Stats, request: &Request) {
        let demotions = stats.demotions();
        if demotions <= self.seen {
            return;
        }
        self.seen = demotions;
        // 0 allows no promotion after the first demotion, as 1 does
        if demotions >= u64::from(request.demotions_max.max(1)) {
            self.since = None;
            if !self.capped {
                self.capped = true;
                events::capped(demotions, request.demotions_max);
            }
            return;
        }
        self.restart(stats);
    }

    /// Whether a thread that just asked may be promoted now; after a
    /// demotion it waits a clean stretch instead.
    pub(super) fn asked(&mut self, stats: &Stats) -> bool {
        if self.seen == 0 {
            return true;
        }
        if !self.capped {
            self.restart(stats);
        }
        false
    }

    /// Whether the clean stretch has run its full length; a heavy callback
    /// restarts it.
    pub(super) fn due(&mut self, stats: &Stats, request: &Request) -> bool {
        let Some(since) = self.since else {
            return false;
        };
        if stats.take_heavy() {
            self.since = Some(Instant::now());
            return false;
        }
        if since.elapsed() < wait(request.recover, self.seen) {
            return false;
        }
        self.since = None;
        true
    }

    fn restart(&mut self, stats: &Stats) {
        // load while still realtime says nothing of normal priority
        stats.take_heavy();
        self.since = Some(Instant::now());
    }
}

/// `recover`, doubled for each demotion after the first.
fn wait(recover: Duration, demotions: u64) -> Duration {
    let doublings = u32::try_from(demotions.saturating_sub(1)).unwrap_or(u32::MAX);
    recover.saturating_mul(1u32.checked_shl(doublings).unwrap_or(u32::MAX))
}
