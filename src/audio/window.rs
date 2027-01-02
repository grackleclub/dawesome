//! One window of a run's readings, for the periodic `stream` events: the
//! counts within it, the worst of each gauge within it, and the latest of
//! the rest. Fed the snapshots a caller already takes, so it adds none.

use std::time::{Duration, Instant};

use super::Snapshot;

pub struct Window {
    began: Instant,
    /// the counts when it began
    base: Snapshot,
    /// the window's snapshots, merged
    seen: Snapshot,
}

impl Window {
    pub fn new(now: Instant) -> Self {
        Self {
            began: now,
            base: Snapshot::default(),
            seen: Snapshot::default(),
        }
    }

    pub fn saw(&mut self, snap: &Snapshot) {
        self.seen.merge(snap);
    }

    /// When a window of length `every` ends.
    pub fn ends(&self, every: Duration) -> Instant {
        self.began + every
    }

    pub fn due(&self, now: Instant, every: Duration) -> bool {
        now >= self.ends(every)
    }

    /// Ends the window at `now`, returning its length and readings, and
    /// begins the next.
    pub fn close(&mut self, now: Instant) -> (Duration, Snapshot) {
        let readings = self.seen.since(&self.base);
        let length = now.saturating_duration_since(self.began);
        self.base = std::mem::take(&mut self.seen);
        self.began = now;
        (length, readings)
    }
}

impl Snapshot {
    /// This snapshot with each count taken from `base` onward.
    fn since(&self, base: &Snapshot) -> Snapshot {
        let less = |now: u64, then: u64| now.saturating_sub(then);
        Snapshot {
            frames: less(self.frames, base.frames),
            clipped: less(self.clipped, base.clipped),
            non_finite: less(self.non_finite, base.non_finite),
            overruns: less(self.overruns, base.overruns),
            input_overruns: less(self.input_overruns, base.input_overruns),
            errors: less(self.errors, base.errors),
            stalls: less(self.stalls, base.stalls),
            dropped: less(self.dropped, base.dropped),
            output_tee_dropped: less(self.output_tee_dropped, base.output_tee_dropped),
            instrument_tee_dropped: less(self.instrument_tee_dropped, base.instrument_tee_dropped),
            timing_dropped: less(self.timing_dropped, base.timing_dropped),
            input_errors: less(self.input_errors, base.input_errors),
            input_audio_tee_dropped: less(
                self.input_audio_tee_dropped,
                base.input_audio_tee_dropped,
            ),
            input_audio_errors: less(self.input_audio_errors, base.input_audio_errors),
            ..self.clone()
        }
    }
}

#[cfg(test)]
mod tests;
