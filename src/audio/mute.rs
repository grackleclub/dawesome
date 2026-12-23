//! A mute, faded so it never clicks.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// Fades to silence while its flag is set, read once per buffer.
pub(crate) struct Mute {
    flag: Arc<AtomicBool>,
    /// the last frame's level, 0 to 1
    gain: f32,
    target: f32,
    step: f32,
}

impl Mute {
    /// Fades over `frames`, at least one.
    pub(crate) fn new(flag: Arc<AtomicBool>, frames: usize) -> Self {
        Self {
            flag,
            gain: 1.0,
            target: 1.0,
            step: 1.0 / frames.max(1) as f32,
        }
    }

    /// Fades over `fade` at `sample_rate`.
    pub(crate) fn over(flag: Arc<AtomicBool>, fade: Duration, sample_rate: f32) -> Self {
        let frames = (fade.as_secs_f32() * sample_rate).round();
        Self::new(flag, frames as usize)
    }

    /// Takes the flag for the frames until the next read.
    pub(crate) fn read(&mut self) {
        self.target = match self.flag.load(Ordering::Relaxed) {
            true => 0.0,
            false => 1.0,
        };
    }

    /// Whether it lets everything through and will until the next read.
    pub(crate) fn settled_open(&self) -> bool {
        self.gain == 1.0 && self.target == 1.0
    }

    /// The next frame's gain, one step nearer the target.
    #[inline]
    pub(crate) fn next(&mut self) -> f32 {
        if self.gain != self.target {
            self.gain = match self.target > self.gain {
                true => (self.gain + self.step).min(self.target),
                false => (self.gain - self.step).max(self.target),
            };
        }
        self.gain
    }

    /// Scales `out`, one gain step per frame.
    pub(crate) fn apply(&mut self, out: &mut [f32], channels: usize) {
        self.read();
        if self.gain == self.target {
            if self.target == 0.0 {
                out.fill(0.0);
            }
            return;
        }
        for frame in out.chunks_mut(channels.max(1)) {
            let gain = self.next();
            for sample in frame {
                *sample *= gain;
            }
        }
    }
}

#[cfg(test)]
mod tests;
