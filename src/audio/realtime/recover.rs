//! When a demoted callback may be promoted again: after a clean stretch at
//! normal priority that doubles with each demotion, until the run's cap.

use std::time::{Duration, Instant};

use super::super::device::Promotion;
use super::{events, Request};
use crate::spec::StreamName;

/// The helper's view of its stream's demotions this run.
pub(super) struct Recovery {
    stream: StreamName,
    /// demotions acted on
    seen: u64,
    /// when the current clean stretch began; None when none is running
    since: Option<Instant>,
    capped: bool,
}

impl Recovery {
    pub(super) fn new(stream: StreamName) -> Self {
        Self {
            stream,
            seen: 0,
            since: None,
            capped: false,
        }
    }

    /// Whether a clean stretch is running, so the helper must wake to end
    /// it.
    pub(super) fn pending(&self) -> bool {
        self.since.is_some()
    }

    /// Takes in demotions since the last look, each restarting the
    /// stretch.
    pub(super) fn observe(&mut self, promotion: &Promotion, request: &Request) {
        let demotions = promotion.demotions();
        if demotions <= self.seen {
            return;
        }
        self.seen = demotions;
        // 0 allows no promotion after the first demotion, as 1 does
        if demotions >= u64::from(request.demotions_max.max(1)) {
            self.since = None;
            if !self.capped {
                self.capped = true;
                events::capped(self.stream, demotions, request.demotions_max);
            }
            return;
        }
        self.restart(promotion);
    }

    /// Whether a thread that just asked may be promoted now; after a
    /// demotion it waits a clean stretch instead.
    pub(super) fn asked(&mut self, promotion: &Promotion) -> bool {
        if self.seen == 0 {
            return true;
        }
        if !self.capped {
            self.restart(promotion);
        }
        false
    }

    /// Whether the clean stretch has run its full length; a heavy callback
    /// restarts it.
    pub(super) fn due(&mut self, promotion: &Promotion, request: &Request) -> bool {
        let Some(since) = self.since else {
            return false;
        };
        if promotion.take_heavy() {
            self.since = Some(Instant::now());
            return false;
        }
        if since.elapsed() < wait(request.recover, self.seen) {
            return false;
        }
        self.since = None;
        true
    }

    fn restart(&mut self, promotion: &Promotion) {
        // load while still realtime says nothing of normal priority
        promotion.take_heavy();
        self.since = Some(Instant::now());
    }
}

/// `recover`, doubled for each demotion after the first.
fn wait(recover: Duration, demotions: u64) -> Duration {
    let doublings = u32::try_from(demotions.saturating_sub(1)).unwrap_or(u32::MAX);
    recover.saturating_mul(1u32.checked_shl(doublings).unwrap_or(u32::MAX))
}
