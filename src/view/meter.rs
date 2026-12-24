//! Level meter ballistics: instant attack and linear fallback,
//! on a decibel scale. Pure arithmetic, so it is tested without a
//! terminal or a device, the way `table::commas` is.

use std::time::Duration;

/// Amplitude to a 0.0..1.0 scale position, logarithmically, with `floor_db`
/// (below 0) at the bottom. Amplitudes at or below the floor read as empty.
///
/// Meters on real gear are logarithmic because hearing is: -20 dBFS is a
/// healthy signal that a linear bar would draw one tenth full.
pub(crate) fn scale(amplitude: f32, floor_db: f32) -> f32 {
    if amplitude <= 0.0 {
        return 0.0;
    }
    let db = 20.0 * amplitude.log10();
    ((db - floor_db) / -floor_db).clamp(0.0, 1.0)
}

/// Milliseconds to a 0.0..1.0 scale position, logarithmically, from
/// `floor_ms` to `ceil_ms` (both above 0). At or below the floor reads as
/// empty.
///
/// Latency stages span four decades, and on a linear bar the ones under a
/// millisecond would draw as nothing beside the output device.
pub(crate) fn ms_scale(ms: f32, floor_ms: f32, ceil_ms: f32) -> f32 {
    if ms <= floor_ms {
        return 0.0;
    }
    ((ms / floor_ms).log10() / (ceil_ms / floor_ms).log10()).clamp(0.0, 1.0)
}

/// The powers of ten from `floor_ms` to `ceil_ms`, both ends included
/// where they are one, for ticks and labels on [`ms_scale`].
pub(crate) fn decades(floor_ms: f32, ceil_ms: f32) -> Vec<f32> {
    // a hair of slack, so 0.01 written in Lua counts as 10^-2
    let first = (floor_ms.log10() - 1e-4).ceil() as i32;
    let last = (ceil_ms.log10() + 1e-4).floor() as i32;
    (first..=last).map(|power| 10f32.powi(power)).collect()
}

/// A decade as an axis label: as many decimals as it needs, and none above 1.
pub(crate) fn decade_label(ms: f32) -> String {
    let decimals = (-ms.log10().round()).max(0.0) as usize;
    format!("{ms:.decimals$}")
}

/// Frames of history kept. A wider terminal shows more of it; the oldest
/// fall off the left edge.
const HISTORY: usize = 240;

/// Bar heights a level is quantised to.
///
/// A fixed ceiling, so bars are absolute: a given height always means the
/// same level. Letting the chart scale to its own contents would draw a
/// quiet passage as tall as a loud one.
pub(crate) const STEPS: u64 = 100;

/// Per-frame peak, newest first, with the frames that clipped marked.
///
/// Height says how loud the frame was and the flag says whether it
/// clipped, because clipping is an attribute of a loud frame rather than a
/// separate measurement.
/// Newest-first matches `RenderDirection::RightToLeft`, which draws index 0
/// at the right edge and drops whatever does not fit from the far end.
#[derive(Debug, Default)]
pub(crate) struct PeakHistory {
    history: std::collections::VecDeque<(u64, bool)>,
}

impl PeakHistory {
    /// Fold in one frame: a scale position, and whether it clipped.
    pub(crate) fn push(&mut self, scaled: f32, clipped: bool) {
        let level = (scaled.clamp(0.0, 1.0) * STEPS as f32).round() as u64;
        self.history.push_front((level, clipped));
        self.history.truncate(HISTORY);
    }

    /// Newest first, as (height, clipped) pairs. Deliberately not a
    /// ratatui type: the arithmetic here stays testable without a terminal.
    #[cfg(test)]
    pub(crate) fn history(&self) -> impl Iterator<Item = (u64, bool)> + '_ {
        self.history.iter().copied()
    }

    /// Newest first, in the two parts the ring holds it in.
    pub(crate) fn parts(&self) -> [&[(u64, bool)]; 2] {
        let (front, back) = self.history.as_slices();
        [front, back]
    }
}

/// A bar that rises instantly and falls slowly.
///
/// Its position is a scale fraction, not an amplitude: the ballistics run
/// in the decibel domain, which is how a PPM's decay is specified.
#[derive(Debug, PartialEq)]
pub(crate) struct Meter {
    level: f32,
    /// how long a fall across the whole scale takes
    fall_time: Duration,
}

impl Meter {
    /// An empty meter. `fall` must be above zero: the fall rate divides by
    /// it, and `settings.lua` checks it.
    pub(crate) fn new(fall: Duration) -> Self {
        Self {
            level: 0.0,
            fall_time: fall,
        }
    }

    /// Fold in one reading, `dt` after the last.
    pub(crate) fn update(&mut self, scaled: f32, dt: Duration) {
        let scaled = scaled.clamp(0.0, 1.0);
        let fall = dt.as_secs_f32() / self.fall_time.as_secs_f32();

        // attack is instant: a peak drawn late is a peak not drawn
        self.level = if scaled >= self.level {
            scaled
        } else {
            (self.level - fall).max(scaled)
        };
    }

    pub(crate) fn level(&self) -> f32 {
        self.level
    }
}

#[cfg(test)]
mod tests;
