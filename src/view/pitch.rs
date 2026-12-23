//! Pitch: the strongest period in a window of samples, and its nearest
//! note.
//!
//! Only `core` and `alloc`, so it can run on an embedded display. A
//! non-finite sample reads as no pitch rather than garbage.

use alloc::vec::Vec;

use crate::approx;
use crate::view::widgets::tuner::Reading;

/// The fewest samples read; more costs frame time for no accuracy, unless
/// the lowest pitch needs them.
const WINDOW: usize = 4096;
/// Squared, so 0.5 correlation.
const MIN_SCORE: f32 = 0.25;
/// Squared RMS of silence, -60 dBFS.
const MIN_POWER: f32 = 1e-6;
/// A shorter period within this share of the best wins, so a fundamental
/// is not taken for its multiple. Squared, so 0.9.
const SHARE: f32 = 0.81;

const NOTES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// In hz, from `tui.monitor.tuner_low` and `tuner_high`: 25 to 2000 by
/// default.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Range {
    pub(crate) low: f32,
    pub(crate) high: f32,
}

/// The longest period read, in samples: at a high rate a low bound past
/// it reads nothing rather than costing more each frame.
const LONGEST: usize = 4096;

/// Samples `detect` reads: 4096, or two of `low`'s periods and a little
/// when longer, so its period fits twice.
pub(crate) fn window(sample_rate: f32, low: f32) -> usize {
    WINDOW.max(2 * longest(sample_rate, low) + 4)
}

fn longest(sample_rate: f32, low: f32) -> usize {
    ((sample_rate / low) as usize).min(LONGEST)
}

/// The pitch of `samples` in hz within `range`; `None` for silence, noise
/// or a non-finite sample. `scores` is scratch, so calls do not allocate.
pub(crate) fn detect(
    samples: &[f32],
    sample_rate: f32,
    range: Range,
    scores: &mut Vec<f32>,
) -> Option<f32> {
    let newest = window(sample_rate, range.low);
    let window = &samples[samples.len().saturating_sub(newest)..];
    if window.iter().any(|sample| !sample.is_finite()) {
        return None;
    }
    let power = window.iter().map(|s| s * s).sum::<f32>() / window.len().max(1) as f32;
    if power < MIN_POWER {
        return None;
    }

    // one lag past each end, so a period at the limit can be a peak
    let shortest = (approx::ceil(sample_rate / range.high) as usize).saturating_sub(1);
    let longest = (longest(sample_rate, range.low) + 1).min(window.len() / 2);
    if shortest < 1 || longest < shortest + 2 {
        return None;
    }

    scores.clear();
    // f64, since they shrink by subtraction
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

/// Zero when the halves run against each other. `first` and `second` are
/// the energies of the leading and trailing `len - lag` samples.
fn score(window: &[f32], lag: usize, first: f64, second: f64) -> f32 {
    let cross = cross(&window[..window.len() - lag], &window[lag..]);
    if cross <= 0.0 {
        return 0.0;
    }
    (f64::from(cross * cross) / (first * second)) as f32
}

/// Summed in 8 lanes so it vectorizes without fast-math.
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

/// The note nearest `hz`, a positive finite pitch.
pub(crate) fn name(hz: f32) -> Reading {
    let cents = round(1200.0 * approx::log2(hz / 440.0));
    // counted from A4, MIDI 69
    let semitones = (cents + 50).div_euclid(100);
    let midi = 69 + semitones;
    Reading {
        note: NOTES[midi.rem_euclid(12) as usize],
        octave: midi.div_euclid(12) - 1,
        cents: cents - semitones * 100,
        hz,
    }
}

/// Halves round up.
fn round(x: f32) -> i32 {
    -(approx::ceil(-x - 0.5) as i32)
}

#[cfg(test)]
mod tests;
