//! The output's mute: silence, faded in and out so it never clicks.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// How long the output takes to fade out on mute, and back in on unmute.
pub(crate) const RAMP: Duration = Duration::from_millis(5);

/// Read once per buffer; while set, the output fades to silence and stays
/// there, and once cleared it fades back.
pub(crate) struct Mute {
    flag: Arc<AtomicBool>,
    /// the level the last frame played at, 0 to 1
    gain: f32,
    /// the gain a frame moves toward its target
    step: f32,
}

impl Mute {
    /// Fading over `frames` frames, at least one.
    pub(crate) fn new(flag: Arc<AtomicBool>, frames: usize) -> Self {
        Self {
            flag,
            gain: 1.0,
            step: 1.0 / frames.max(1) as f32,
        }
    }

    /// Scale each frame of `out` by the gain, stepped toward the flag's
    /// target first.
    pub(crate) fn apply(&mut self, out: &mut [f32], channels: usize) {
        let target = match self.flag.load(Ordering::Relaxed) {
            true => 0.0,
            false => 1.0,
        };
        if self.gain == target {
            if target == 0.0 {
                out.fill(0.0);
            }
            return;
        }
        for frame in out.chunks_mut(channels.max(1)) {
            self.gain = match target > self.gain {
                true => (self.gain + self.step).min(target),
                false => (self.gain - self.step).max(target),
            };
            for sample in frame {
                *sample *= self.gain;
            }
        }
    }
}

#[cfg(test)]
mod tests;
