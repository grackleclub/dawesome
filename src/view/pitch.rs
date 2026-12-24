//! Pitch: the strongest period in a window of samples, and its nearest
//! note.
//!
//! Only `core` and `alloc`, so it can run on an embedded display. A
//! non-finite sample reads as no pitch rather than garbage.

use alloc::vec::Vec;

use crate::approx;
use crate::view::widgets::tuner::Reading;

/// From `monitor.tuner`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Detect {
    /// Hz
    pub(crate) low: f32,
    /// Hz
    pub(crate) high: f32,
    /// Seconds read, unless two of `low`'s periods need more.
    pub(crate) window: f32,
    /// The correlation, 0 to 1, a period needs to read as a pitch.
    pub(crate) clarity: f32,
    /// A shorter period within this share of the best wins, so a
    /// fundamental is not taken for its multiple.
    pub(crate) harmonic: f32,
    /// Mean squared sample of silence.
    pub(crate) floor: f32,
}

/// The longest period read, in samples: at a high rate a low bound past
/// it reads nothing rather than costing more each frame.
const LONGEST: usize = 4096;

/// Samples `detect` reads: its window, or two of `low`'s periods and a
/// little when longer, so its period fits twice.
pub(crate) fn window(sample_rate: f32, detect: &Detect) -> usize {
    let fewest = (detect.window * sample_rate) as usize;
    fewest.max(2 * longest(sample_rate, detect.low) + 4)
}

fn longest(sample_rate: f32, low: f32) -> usize {
    ((sample_rate / low) as usize).min(LONGEST)
}

/// The pitch of `samples` in hz within `detect`'s range; `None` for
/// silence, noise or a non-finite sample. `scores` is scratch, so calls
/// do not allocate.
pub(crate) fn detect(
    samples: &[f32],
    sample_rate: f32,
    detect: Detect,
    scores: &mut Vec<f32>,
) -> Option<f32> {
    let newest = window(sample_rate, &detect);
    let window = &samples[samples.len().saturating_sub(newest)..];
    if window.iter().any(|sample| !sample.is_finite()) {
        return None;
    }
    let power = window.iter().map(|s| s * s).sum::<f32>() / window.len().max(1) as f32;
    if power < detect.floor {
        return None;
    }

    // one lag past each end, so a period at the limit can be a peak
    let shortest = (approx::ceil(sample_rate / detect.high) as usize).saturating_sub(1);
    let longest = (longest(sample_rate, detect.low) + 1).min(window.len() / 2);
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
    // scores are squared correlations
    if best < detect.clarity * detect.clarity {
        return None;
    }
    let share = detect.harmonic * detect.harmonic;
    let at = peaks().find(|&at| scores[at] >= best * share)?;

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

/// The note of `tuning`, Hz by MIDI note, nearest `hz`, a positive
/// finite pitch; `None` when `tuning` is empty.
pub(crate) fn nearest(hz: f32, tuning: &[f32]) -> Option<Reading> {
    // the ratio either way, so no log until the winner
    let apart = |note: f32| if hz > note { hz / note } else { note / hz };
    let (note, at) = tuning
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| apart(**a).total_cmp(&apart(**b)))?;
    Some(Reading {
        note: u8::try_from(note).unwrap_or(u8::MAX),
        cents: 1200.0 * approx::log2(hz / at),
        hz,
    })
}

#[cfg(test)]
mod tests;
