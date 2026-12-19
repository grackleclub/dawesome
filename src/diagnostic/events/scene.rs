//! One event per [`crate::spec::DiagnosticKind`] a scene warns of.

use tracing::warn;

use super::{Where, TARGET};

pub(super) fn wave_clamped(w: &Where, wave: Option<usize>, points: usize) {
    warn!(
        target: TARGET,
        kind = "wave_clamped",
        wave,
        points,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn seam(w: &Where, wave: Option<usize>, seam: f32) {
    warn!(
        target: TARGET,
        kind = "seam",
        wave,
        seam = super::short(seam),
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn dc_offset(w: &Where, wave: Option<usize>, dc: f32) {
    warn!(
        target: TARGET,
        kind = "dc_offset",
        wave,
        dc = super::short(dc),
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn no_rising_zero(w: &Where, wave: Option<usize>) {
    warn!(
        target: TARGET,
        kind = "no_rising_zero",
        wave,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn low_peak(w: &Where, wave: Option<usize>, peak: f32) {
    warn!(
        target: TARGET,
        kind = "low_peak",
        wave,
        peak = super::short(peak),
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn release_zero(w: &Where) {
    warn!(
        target: TARGET,
        kind = "release_zero",
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn curve_clamped(w: &Where, field: &str, points: usize) {
    warn!(
        target: TARGET,
        kind = "curve_clamped",
        field = field,
        points,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn lfo_clamped(w: &Where, points: usize) {
    warn!(
        target: TARGET,
        kind = "lfo_clamped",
        points,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn slope_clamped(w: &Where, index: usize, points: usize) {
    warn!(
        target: TARGET,
        kind = "slope_clamped",
        index,
        points,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn cutoff_above(w: &Where, cutoff: f64, ceiling: f64, sample_rate: u32) {
    warn!(
        target: TARGET,
        kind = "cutoff_above",
        cutoff,
        ceiling,
        sample_rate,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn cutoff_below(w: &Where, cutoff: f64, floor: f64) {
    warn!(
        target: TARGET,
        kind = "cutoff_below",
        cutoff,
        floor,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn above_nyquist(
    w: &Where,
    first: u8,
    last: u8,
    count: usize,
    nyquist: f32,
    sample_rate: u32,
) {
    warn!(
        target: TARGET,
        kind = "above_nyquist",
        first,
        last,
        count,
        nyquist = super::short(nyquist),
        sample_rate,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn one_waveform(w: &Where, field: &str) {
    warn!(
        target: TARGET,
        kind = "one_waveform",
        field = field,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn instruments(w: &Where, built: usize, most: usize) {
    warn!(
        target: TARGET,
        kind = "instruments",
        built,
        most,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn keyboard_unconnected(w: &Where) {
    warn!(
        target: TARGET,
        kind = "keyboard_unconnected",
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn midi_unconnected(w: &Where) {
    warn!(
        target: TARGET,
        kind = "midi_unconnected",
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn key_taken(w: &Where, key: &str, written: &str, default: &str, left: &[String]) {
    warn!(
        target: TARGET,
        kind = "key_taken",
        key = key,
        written = written,
        default = default,
        left = %left.join(", "),
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn left_out(w: &Where, name: &str, error: &str) {
    warn!(
        target: TARGET,
        kind = "left_out",
        name = name,
        error = error,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}
