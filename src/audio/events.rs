//! What `output.audio` and `input.audio` log. Each function is one event:
//! the target is the stream, the message names the event, and every
//! value is a field.

use std::io;
use std::time::Duration;

use tracing::{debug, error, info, warn};

use super::fault::{ms, us_ms, Fault};
use super::sample_type::SampleType;
use crate::spec::{BufferOrigin, Severity, StreamName};

/// `$level!` at `$stream`'s target; a callsite's target is fixed, so each
/// stream has its own.
macro_rules! at_stream {
    ($level:ident, $stream:expr, $($rest:tt)+) => {
        match $stream {
            StreamName::OutputAudio => $level!(target: "output.audio", $($rest)+),
            StreamName::InputAudio => $level!(target: "input.audio", $($rest)+),
        }
    };
}

/// The stream's settings, before it is built; `buffer` frames asked
/// for, 0 for the platform's, given by `source`.
pub(crate) fn negotiated(
    stream: StreamName,
    device: &str,
    sample_rate: u32,
    channels: usize,
    sample_type: SampleType,
    buffer: u32,
    source: BufferOrigin,
) {
    at_stream!(
        info,
        stream,
        device,
        sample_rate,
        channels,
        ?sample_type,
        buffer,
        source = source.name(),
        "negotiated"
    );
}

pub(crate) fn no_input(device: &str, error: &str) {
    debug!(target: "input.audio", device, error, "none");
}

pub(crate) fn unreadable(device: &str, sample_type: SampleType, channels: u16) {
    debug!(target: "input.audio", device, ?sample_type, channels, "unreadable");
}

/// The output plays without the input.
pub(crate) fn input_failed(device: &str, error: &str) {
    debug!(target: "input.audio", device, error, "start failed");
}

pub(crate) fn measured(device: &str, wanted: u32, got: u32) {
    info!(target: "output.audio", device, wanted, got, "buffer measured");
}

pub(crate) fn stalled(stream: StreamName, device: &str, buffer: u32, silent: Duration) {
    at_stream!(
        error,
        stream,
        device,
        buffer,
        silent_ms = ms(silent),
        alert = true,
        "stalled"
    );
}

pub(crate) fn ignored(device: &str, wanted: u32, got: u32) {
    warn!(
        target: "output.audio",
        device,
        wanted,
        got,
        "buffer size ignored by the device; not stepping"
    );
}

pub(crate) fn fell_back(device: &str, attempt: u32, current: u32, next: u32) {
    error!(
        target: "output.audio",
        device,
        attempt,
        buffer_current = current,
        buffer_next = next,
        "trying larger buffer"
    );
}

pub(crate) fn reopening(stream: StreamName, device: &str) {
    at_stream!(debug, stream, device, "reopening");
}

pub(crate) fn reopened(stream: StreamName, device: &str, buffer: u32, silent: Duration) {
    at_stream!(
        info,
        stream,
        device,
        buffer,
        silent_ms = ms(silent),
        "reopened"
    );
}

pub(crate) fn reopen_failed(stream: StreamName, device: &str, error: &str, retry: Duration) {
    at_stream!(
        error,
        stream,
        device,
        error,
        retry_ms = ms(retry),
        "reopen failed"
    );
}

/// Output samples clipped since the view's last frame, at the level
/// `log.clip` sets.
pub(crate) fn clipped(severity: Severity, samples: u64, total: u64) {
    match severity {
        Severity::Debug => debug!(target: "output.audio", samples, total, "clipped"),
        Severity::Info => info!(target: "output.audio", samples, total, "clipped"),
        Severity::Warn => warn!(target: "output.audio", samples, total, "clipped"),
        Severity::Error => error!(target: "output.audio", samples, total, "clipped"),
    }
}

/// What output.audio on `device` did in one `window`: counts within it,
/// the worst of each gauge, realtime as it is now, and the run's
/// demotions.
pub fn stream(device: &str, window: Duration, snap: &super::Snapshot) {
    info!(
        target: "output.audio",
        window_ms = ms(window),
        device,
        buffer = snap.buffer_frames,
        budget_ms = us_ms(snap.budget_us),
        frames = snap.frames,
        load = snap.load,
        callback_max_ms = us_ms(snap.callback_us_max),
        // absent when no callback had audio queued ahead of it
        margin_min_ms = snap.margin_us_min.map(|us| f64::from(us) / 1000.0),
        output_ms = us_ms(snap.output_us),
        overruns = snap.overruns,
        errors = snap.errors,
        stalls = snap.stalls,
        clipped = snap.clipped,
        non_finite = snap.non_finite,
        peak = snap.peak,
        realtime = snap.realtime.name(),
        demotions = snap.demotions,
        "stream"
    );
}

/// What input.audio on `device` did in one `window`, as [`stream`].
pub fn input_stream(device: &str, window: Duration, snap: &super::Snapshot) {
    info!(
        target: "input.audio",
        window_ms = ms(window),
        device,
        buffer = snap.input_buffer_frames,
        budget_ms = us_ms(snap.input_budget_us),
        load = snap.input_load,
        overruns = snap.input_overruns,
        errors = snap.input_audio_errors,
        peak = snap.input_audio_peak,
        tee_dropped = snap.input_audio_tee_dropped,
        realtime = snap.input_realtime.name(),
        demotions = snap.input_demotions,
        "stream"
    );
}

/// Faults a full ring could not hold, since the last drain: their own
/// events are gone, so this is the only record of them.
pub(crate) fn faults_lost(faults: u64) {
    error!(target: "log", faults, alert = true, "faults lost");
}

/// Every fault logs, unthrottled. An error is something heard, or our own
/// callback over its budget: an underrun, an overrun, a lost event, or
/// lost input that may feed the output. Alerts correlate with bad sound.
pub(crate) fn fault(fault: Fault, device: &str) {
    match fault {
        Fault::Underrun {
            stream,
            buffer,
            streak,
            last_callback_us,
        } => at_stream!(
            error,
            stream,
            device,
            buffer,
            streak,
            last_callback_ms = us_ms(last_callback_us),
            alert = true,
            "underrun"
        ),
        Fault::Overrun {
            stream,
            used_us,
            budget_us,
        } => at_stream!(
            error,
            stream,
            device,
            actual_ms = us_ms(used_us),
            budget_ms = us_ms(budget_us),
            alert = true,
            "overrun"
        ),
        Fault::OutputAudio(kind) => warn!(target: "output.audio", device, "{kind}"),
        Fault::InputAudio(kind) => warn!(target: "input.audio", device, "{kind}"),
        Fault::Dropped => error!(
            target: "input",
            queue = "live events",
            alert = true,
            "dropped"
        ),
        Fault::InputAudioTeeDropped { frames } => {
            // the view's alone: a drop costs a monitor, not sound
            warn!(target: "input.audio", device, frames, "tee dropped");
        }
        Fault::OutputAudioTeeDropped { frames } => {
            warn!(target: "output.audio", device, frames, "tee dropped");
        }
        Fault::InstrumentTeeDropped { frames } => {
            warn!(target: "instrument", frames, "tee dropped");
        }
        Fault::TimingDropped { records } => {
            warn!(target: "output.audio", device, records, "timing dropped");
        }
        Fault::InputKeyboard(kind) => warn!(
            target: "input.keyboard",
            error = %io::Error::from(kind),
            "read failed"
        ),
    }
}
