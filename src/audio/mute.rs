//! The output's mute, faded so it never clicks.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
/// Fades the output to silence while its flag is set, read once per buffer.
pub(crate) struct Mute {
    flag: Arc<AtomicBool>,
    /// the last frame's level, 0 to 1
    gain: f32,
    step: f32,
}

impl Mute {
    /// Fades over `frames`, at least one.
    pub(crate) fn new(flag: Arc<AtomicBool>, frames: usize) -> Self {
        Self {
            flag,
            gain: 1.0,
            step: 1.0 / frames.max(1) as f32,
        }
    }

    /// Scales `out`, one gain step per frame.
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
