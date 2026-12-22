//! Pitch: the strongest period in a window of samples, and the note it
//! sounds nearest.
//!
//! Only `core` and `alloc`, so it can run on an embedded display. Samples
//! come straight from an instrument's tee, so a non-finite one reads as no
//! pitch rather than garbage.

use alloc::vec::Vec;
use core::fmt;

use crate::approx;

/// The lowest and highest pitch looked for, in hz.
const LOW_HZ: f32 = 40.0;
const HIGH_HZ: f32 = 2000.0;
/// The newest samples read; more would cost frame time for no accuracy.
const WINDOW: usize = 4096;
/// The squared correlation a period needs to count, so 0.5 correlation.
const MIN_SCORE: f32 = 0.25;
/// The squared RMS below which a window is silence, -60 dBFS.
const MIN_POWER: f32 = 1e-6;
/// A shorter period within this share of the best wins, so a fundamental
/// is not mistaken for its own multiple; squared, so 0.9 of the best.
const SHARE: f32 = 0.81;

const NOTES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// A pitch against A440 in twelve-tone equal temperament.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Reading {
    pub(crate) note: &'static str,
    pub(crate) octave: i32,
    /// from the nearest note, -50 to 50
    pub(crate) cents: i32,
}

impl fmt::Display for Reading {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}{:+}", self.note, self.octave, self.cents)
    }
}

/// The pitch of `samples` in hz, from the strongest period between 40 hz
/// and 2 khz; `None` for silence, noise, or a non-finite sample.
///
/// Normalised autocorrelation over the newest 4096 samples, refined by a
/// parabola through the peak. `scores` is scratch, kept by the caller so
/// repeated calls allocate nothing.
pub(crate) fn detect(samples: &[f32], sample_rate: f32, scores: &mut Vec<f32>) -> Option<f32> {
    let window = &samples[samples.len().saturating_sub(WINDOW)..];
    if window.iter().any(|sample| !sample.is_finite()) {
        return None;
    }
    let power = window.iter().map(|s| s * s).sum::<f32>() / window.len().max(1) as f32;
    if power < MIN_POWER {
        return None;
    }

    // one lag past each end, so a period at the limit can be a peak
    let shortest = (approx::ceil(sample_rate / HIGH_HZ) as usize).saturating_sub(1);
    let longest = ((sample_rate / LOW_HZ) as usize + 1).min(window.len() / 2);
    if shortest < 1 || longest < shortest + 2 {
        return None;
    }

    scores.clear();
    // each lag's energies in f64, since they shrink by subtraction
    let energy = |part: &[f32]| part.iter().map(|&s| f64::from(s * s)).sum::<f64>();
    let mut first = energy(&window[..window.len() - shortest]);
    let mut second = energy(&window[shortest..]);
    for lag in shortest..=longest {
        scores.push(score(window, lag, first, second));
        let (gone, went) = (window[window.len() - lag - 1], window[lag]);
        first -= f64::from(gone * gone);
        second -= f64::from(went * went);
    }
    let scores = &scores[..];
    let peaks = || {
        (1..scores.len() - 1)
            .filter(|&at| scores[at] > scores[at - 1] && scores[at] >= scores[at + 1])
    };
    let best = peaks().map(|at| scores[at]).fold(0.0, f32::max);
    if best < MIN_SCORE {
        return None;
    }
    let at = peaks().find(|&at| scores[at] >= best * SHARE)?;

    let (before, here, after) = (scores[at - 1], scores[at], scores[at + 1]);
    let bend = before - 2.0 * here + after;
    let shift = if bend < 0.0 {
        0.5 * (before - after) / bend
    } else {
        0.0
    };
    Some(sample_rate / ((shortest + at) as f32 + shift))
}

/// The squared correlation of `window` with itself `lag` samples on, or
/// zero when they run against each other. `first` and `second` are the
/// energies of the leading and trailing `len - lag` samples.
fn score(window: &[f32], lag: usize, first: f64, second: f64) -> f32 {
    let cross = cross(&window[..window.len() - lag], &window[lag..]);
    if cross <= 0.0 {
        return 0.0;
    }
    (f64::from(cross * cross) / (first * second)) as f32
}

/// The dot product of `head` and `tail`, summed in 8 lanes so it
/// vectorizes without fast-math.
fn cross(head: &[f32], tail: &[f32]) -> f32 {
    let ((heads, head_rest), (tails, tail_rest)) = (head.as_chunks::<8>(), tail.as_chunks::<8>());
    let rest: f32 = head_rest.iter().zip(tail_rest).map(|(a, b)| a * b).sum();
    let mut lanes = [0.0f32; 8];
    for (a, b) in heads.iter().zip(tails) {
        for ((lane, a), b) in lanes.iter_mut().zip(a).zip(b) {
            *lane += a * b;
        }
    }
    lanes.iter().sum::<f32>() + rest
}

/// The note nearest `hz`, a positive finite pitch such as `detect` gives.
pub(crate) fn name(hz: f32) -> Reading {
    let cents = round(1200.0 * approx::log2(hz / 440.0));
    // nearest semitone, counted from the A4 at 69 on the midi scale
    let semitones = (cents + 50).div_euclid(100);
    let midi = 69 + semitones;
    Reading {
        note: NOTES[midi.rem_euclid(12) as usize],
        octave: midi.div_euclid(12) - 1,
        cents: cents - semitones * 100,
    }
}

/// `x` rounded to the nearest whole, halves up.
fn round(x: f32) -> i32 {
    -(approx::ceil(-x - 0.5) as i32)
}

#[cfg(test)]
mod tests;
