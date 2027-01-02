//! What `output.audio` and `input.audio` share: opening the device, the
//! counters, the error for why the output failed, the formats dawesome reads,
//! and the buffer request. Their streams are
//! [`crate::output::audio`] and [`crate::input::audio`].

use cpal::SampleFormat;
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, TryLockError};

use super::fault::{Fault, Reporter, StreamKind};
use super::sample_type::SampleType;
use crate::spec::StreamName;

mod promotion;
pub(crate) use promotion::Promotion;

/// `buffer` as frames asked for; 0 is the platform's.
pub(crate) fn frames(buffer: cpal::BufferSize) -> u32 {
    match buffer {
        cpal::BufferSize::Fixed(frames) => frames,
        cpal::BufferSize::Default => 0,
    }
}

/// A running stream; audio stops when it drops. Named here so holders
/// need not import cpal.
pub use cpal::Stream;

// written by the audio thread, except `dropped` and `stalls`, and read anywhere.
// lock-free because the callback must never block, and Relaxed because
// these are standalone counters, not gates on other memory.
#[derive(Default)]
pub struct Stats {
    /// frames, not samples: one frame is one sample per channel
    pub(crate) frames: AtomicU64,
    pub(crate) clipped: AtomicU64,
    /// NaN or infinite samples, each written as silence
    pub(crate) non_finite: AtomicU64,
    /// callbacks that ran past their deadline, which is the count that
    /// corresponds to something audible
    pub(crate) overruns: AtomicU64,
    /// output.audio's smallest `playback - callback - used` since the last
    /// snapshot: how close a buffer came to being late
    pub(crate) margin_us_min: MinGauge,
    /// errors the driver reported; each kind goes to a fault ring as well
    pub(crate) errors: AtomicU64,
    /// times the callback went uncalled with no error, each of which
    /// reopened the stream; written by the watchdog, not the audio thread
    pub(crate) stalls: AtomicU64,
    /// events the UI thread could not push because the ring was full
    pub(crate) dropped: AtomicU64,
    /// output frames the callback could not push to the output tee because
    /// its ring was full
    pub(crate) output_tee_dropped: AtomicU64,
    /// frames an instrument's full tee could not take
    pub(crate) instrument_tee_dropped: AtomicU64,
    /// timing records the callback could not push because their ring was full
    pub(crate) timing_dropped: AtomicU64,
    /// input.audio frames its callback could not push to its tee because
    /// the ring was full
    pub(crate) input_audio_tee_dropped: AtomicU64,
    /// reads of input that failed, each of which ends the session
    pub(crate) input_errors: AtomicU64,
    pub(crate) peak_bits: AtomicU32,
    /// the input.audio meter's channel, written by its callback
    pub(crate) input_audio_peak_bits: AtomicU32,
    /// the most recent callback's deadline, so it describes a callback that
    /// actually ran
    pub(crate) budget_us: AtomicU32,
    /// the most recent callback's frames, which the driver may vary
    pub(crate) buffer_frames: AtomicU32,
    /// the frames output.audio last asked for, 0 for the platform's
    /// default; written when it opens, which the watchdog may step up
    pub(crate) asked_frames: AtomicU32,
    /// the most recent callback's `playback - callback`
    pub(crate) output_us: AtomicU32,
    pub(crate) callback_us_max: AtomicU32,
    /// the most recent output.audio callback's duration
    pub(crate) callback_us: AtomicU32,
    /// output.audio underruns since its last clean callback
    pub(crate) streak: AtomicU32,
    /// input.audio frames read; the watchdog watches it as it does `frames`
    pub(crate) input_frames: AtomicU64,
    /// input.audio callbacks that ran past their deadline
    pub(crate) input_overruns: AtomicU64,
    /// the same three as for output.audio
    pub(crate) input_buffer_frames: AtomicU32,
    pub(crate) input_callback_us: AtomicU32,
    pub(crate) input_streak: AtomicU32,
    pub(crate) load_bits: AtomicU32,
    /// input.audio's worst fraction of its deadline; a gauge as `load_bits`
    input_load_bits: AtomicU32,
    /// errors input.audio's driver reported; `errors` is output.audio's
    pub(crate) input_audio_errors: AtomicU64,
    /// the most recent input.audio callback's deadline
    pub(crate) input_budget_us: AtomicU32,
    output_promotion: Promotion,
    input_promotion: Promotion,
}

/// What became of the latest request for realtime priority.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Realtime {
    /// none was made: turned off, not yet answered, or not this platform's
    #[default]
    Unasked,
    Promoted,
    Refused,
    /// promoted, then dropped to normal priority past its CPU limit
    Demoted,
}

impl Realtime {
    /// As a log field reads it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Unasked => "unasked",
            Self::Promoted => "promoted",
            Self::Refused => "refused",
            Self::Demoted => "demoted",
        }
    }
}

impl Stats {
    /// The count of errors `stream`'s driver reported.
    pub(crate) fn errors(&self, stream: StreamName) -> &AtomicU64 {
        match stream {
            StreamName::InputAudio => &self.input_audio_errors,
            _ => &self.errors,
        }
    }

    /// `stream`'s realtime record.
    pub(crate) fn promotion(&self, stream: StreamName) -> &Promotion {
        match stream {
            StreamName::InputAudio => &self.input_promotion,
            _ => &self.output_promotion,
        }
    }

    // for non-negative floats the IEEE-754 bit pattern orders the same as
    // the value, so fetch_max on the bits is a correct max on the float
    pub(crate) fn record_peak(&self, peak: f32) {
        self.peak_bits
            .fetch_max(peak.abs().to_bits(), Ordering::Relaxed);
    }

    pub(crate) fn record_input_audio_peak(&self, peak: f32) {
        self.input_audio_peak_bits
            .fetch_max(peak.abs().to_bits(), Ordering::Relaxed);
    }

    pub(crate) fn record_load(&self, load: f32) {
        self.load_bits.fetch_max(load.to_bits(), Ordering::Relaxed);
        self.output_promotion.load(load);
    }

    pub(crate) fn record_input_load(&self, load: f32) {
        self.input_load_bits
            .fetch_max(load.to_bits(), Ordering::Relaxed);
        self.input_promotion.load(load);
    }

    // a gauge like the others: a lifetime max would pin at the loudest
    // moment of the session and never fall, which no meter can read
    fn take_peak(&self) -> f32 {
        f32::from_bits(self.peak_bits.swap(0, Ordering::Relaxed))
    }

    pub(crate) fn record_dropped(&self) {
        self.dropped.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn record_input_error(&self) {
        self.input_errors.fetch_add(1, Ordering::Relaxed);
    }

    /// How long one callback has before the buffer it was handed is late.
    /// Polyphony needs this as a number to know what it can afford, and
    /// asking must not disturb the gauges, so this does not reset.
    pub(crate) fn budget_us(&self) -> u32 {
        self.budget_us.load(Ordering::Relaxed)
    }

    /// Read every counter once. The gauges reset here, so a snapshot
    /// describes the period since the previous one; a lifetime max would be
    /// pinned by the first callback after startup and could never report an
    /// improvement. Taking one reading in one call is what keeps that
    /// resetting correct, since a caller cannot read a gauge twice.
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            frames: self.frames.load(Ordering::Relaxed),
            clipped: self.clipped.load(Ordering::Relaxed),
            non_finite: self.non_finite.load(Ordering::Relaxed),
            overruns: self.overruns.load(Ordering::Relaxed),
            input_overruns: self.input_overruns.load(Ordering::Relaxed),
            errors: self.errors.load(Ordering::Relaxed),
            stalls: self.stalls.load(Ordering::Relaxed),
            dropped: self.dropped.load(Ordering::Relaxed),
            output_tee_dropped: self.output_tee_dropped.load(Ordering::Relaxed),
            instrument_tee_dropped: self.instrument_tee_dropped.load(Ordering::Relaxed),
            timing_dropped: self.timing_dropped.load(Ordering::Relaxed),
            input_errors: self.input_errors.load(Ordering::Relaxed),
            input_audio_tee_dropped: self.input_audio_tee_dropped.load(Ordering::Relaxed),
            peak: self.take_peak(),
            input_audio_peak: f32::from_bits(self.input_audio_peak_bits.swap(0, Ordering::Relaxed)),
            budget_us: self.budget_us(),
            buffer_frames: self.buffer_frames.load(Ordering::Relaxed),
            asked_frames: self.asked_frames.load(Ordering::Relaxed),
            output_us: self.output_us.load(Ordering::Relaxed),
            callback_us_max: self.callback_us_max.swap(0, Ordering::Relaxed),
            load: f32::from_bits(self.load_bits.swap(0, Ordering::Relaxed)),
            input_load: f32::from_bits(self.input_load_bits.swap(0, Ordering::Relaxed)),
            input_audio_errors: self.input_audio_errors.load(Ordering::Relaxed),
            input_budget_us: self.input_budget_us.load(Ordering::Relaxed),
            input_buffer_frames: self.input_buffer_frames.load(Ordering::Relaxed),
            margin_us_min: self.margin_us_min.take(),
            realtime: self.output_promotion.realtime(),
            demotions: self.output_promotion.demotions(),
            input_realtime: self.input_promotion.realtime(),
            input_demotions: self.input_promotion.demotions(),
        }
    }
}

/// A minimum that resets on read. Starts empty, since 0 would read as a
/// recorded value and hold down every later one.
pub(crate) struct MinGauge(AtomicI32);

impl Default for MinGauge {
    fn default() -> Self {
        Self(AtomicI32::new(i32::MAX))
    }
}

impl MinGauge {
    pub(crate) fn record(&self, value: i32) {
        self.0.fetch_min(value, Ordering::Relaxed);
    }

    /// The smallest value since the last take, or `None` if none was
    /// recorded.
    fn take(&self) -> Option<i32> {
        Some(self.0.swap(i32::MAX, Ordering::Relaxed)).filter(|&min| min != i32::MAX)
    }
}

/// One reading of [`Stats`]. Plain data, so a view can render it and a log
/// can carry it as fields without either touching an atomic.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Snapshot {
    pub frames: u64,
    pub clipped: u64,
    pub non_finite: u64,
    pub overruns: u64,
    pub input_overruns: u64,
    pub errors: u64,
    pub stalls: u64,
    pub dropped: u64,
    pub output_tee_dropped: u64,
    pub instrument_tee_dropped: u64,
    pub timing_dropped: u64,
    pub input_errors: u64,
    pub input_audio_tee_dropped: u64,
    pub peak: f32,
    /// the loudest sample of the input.audio meter's channel, 0.0 with
    /// no input.audio
    pub input_audio_peak: f32,
    pub budget_us: u32,
    /// frames the most recent callback was handed; 0 before the first
    pub buffer_frames: u32,
    /// frames output.audio last asked for; 0 for the platform's default
    pub asked_frames: u32,
    /// the most recent callback's `playback - callback`, as the driver
    /// reports it
    pub output_us: u32,
    pub callback_us_max: u32,
    /// worst fraction of the deadline used, 1.0 being the deadline itself
    pub load: f32,
    /// input.audio's worst fraction of its deadline, 0.0 with no
    /// input.audio
    pub input_load: f32,
    /// errors input.audio's driver reported
    pub input_audio_errors: u64,
    pub input_budget_us: u32,
    /// frames the most recent input.audio callback was handed
    pub input_buffer_frames: u32,
    /// output.audio's smallest margin before playback, `None` when no
    /// callback had audio queued ahead of it
    pub margin_us_min: Option<i32>,
    pub realtime: Realtime,
    /// callbacks demoted past their realtime CPU limit this run
    pub demotions: u64,
    pub input_realtime: Realtime,
    pub input_demotions: u64,
}

impl Snapshot {
    /// Fold in the next snapshot of the same run: its counts and latest
    /// readings replace these, and each reset gauge keeps the run's worst.
    pub fn merge(&mut self, next: &Snapshot) {
        let next = next.clone();
        let worst = Snapshot {
            peak: self.peak.max(next.peak),
            input_audio_peak: self.input_audio_peak.max(next.input_audio_peak),
            callback_us_max: self.callback_us_max.max(next.callback_us_max),
            load: self.load.max(next.load),
            input_load: self.input_load.max(next.input_load),
            margin_us_min: match (self.margin_us_min, next.margin_us_min) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            },
            ..next
        };
        *self = worst;
    }
}

/// Why the output device could not be opened or streamed to. The driver's
/// own error rides along as the source where there is one.
#[derive(Debug, Clone, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    #[error("no default output device")]
    NoDevice,

    #[error("reading the output device's default config")]
    Config {
        #[source]
        source: cpal::Error,
    },

    #[error("device wants {format:?}; f32, i16, and i32 are wired up")]
    Format { format: cpal::SampleFormat },

    #[error("device has {channels} channels; 1 to {max} are wired up")]
    Channels { channels: u16, max: usize },

    #[error("settings.lua: buffer.size is {frames}; this device takes {min} to {max}")]
    BufferFrames { frames: u32, min: u32, max: u32 },

    #[error("opening the output stream ({buffer:?})")]
    Stream {
        buffer: cpal::BufferSize,
        #[source]
        source: cpal::Error,
    },

    #[error("starting the output.audio thread")]
    Thread {
        #[source]
        source: Arc<std::io::Error>,
    },

    #[error("opening the input.audio stream")]
    Input {
        #[source]
        source: cpal::Error,
    },

    #[error("the output callback has the player locked")]
    Held,

    #[error("starting the output stream")]
    Play {
        #[source]
        source: cpal::Error,
    },
}

/// A value shared with a callback that only ever `try_lock`s it, so the
/// callback never waits and the owner can take the value back from a
/// stream that has stopped calling it.
pub(crate) struct Slot<T>(pub(crate) Arc<Mutex<Option<T>>>);

impl<T> Slot<T> {
    pub(crate) fn new(value: T) -> Self {
        Self(Arc::new(Mutex::new(Some(value))))
    }

    /// The value, unless it is locked or gone.
    pub(crate) fn take(&self) -> Option<T> {
        match self.0.try_lock() {
            Ok(mut value) => value.take(),
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner().take(),
            Err(TryLockError::WouldBlock) => None,
        }
    }
}

impl<T> Clone for Slot<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

/// The default output device, which `input.audio` reads too.
pub(crate) fn default_device() -> Result<cpal::Device, Error> {
    use cpal::traits::HostTrait;
    cpal::default_host()
        .default_output_device()
        .ok_or(Error::NoDevice)
}

pub(crate) fn readable(format: SampleFormat) -> bool {
    matches!(
        format,
        SampleFormat::F32 | SampleFormat::I16 | SampleFormat::I32
    )
}

/// The buffer to ask for. A size outside the range the device reports is
/// named here, rather than failing later inside the driver. A device that
/// reports no range gets the request as written.
pub(crate) fn buffer_size(
    frames: Option<u32>,
    supported: &cpal::SupportedBufferSize,
) -> Result<cpal::BufferSize, Error> {
    let Some(frames) = frames else {
        return Ok(cpal::BufferSize::Default);
    };
    if let cpal::SupportedBufferSize::Range { min, max } = *supported {
        if !(min..=max).contains(&frames) {
            return Err(Error::BufferFrames { frames, min, max });
        }
    }
    Ok(cpal::BufferSize::Fixed(frames))
}

/// Count a stream error and push its kind; an underrun carries what the
/// counters say of the moment. The driver's message stays behind, since
/// reading it means formatting.
pub(crate) fn stream_error(
    stats: &Stats,
    faults: &mut Reporter,
    error: &cpal::Error,
    stream: StreamName,
) {
    stats.errors(stream).fetch_add(1, Ordering::Relaxed);
    let kind = stream_kind(error.kind());
    let (buffer, callback_us, streak) = match stream {
        StreamName::InputAudio => (
            &stats.input_buffer_frames,
            &stats.input_callback_us,
            &stats.input_streak,
        ),
        _ => (&stats.buffer_frames, &stats.callback_us, &stats.streak),
    };
    faults.push(match (kind, stream) {
        (StreamKind::Underrun, _) => Fault::Underrun {
            stream,
            buffer: buffer.load(Ordering::Relaxed),
            streak: streak.fetch_add(1, Ordering::Relaxed) + 1,
            last_callback_us: callback_us.load(Ordering::Relaxed),
        },
        (_, StreamName::InputAudio) => Fault::InputAudio(kind),
        _ => Fault::OutputAudio(kind),
    });
}

fn stream_kind(kind: cpal::ErrorKind) -> StreamKind {
    use cpal::ErrorKind as Cpal;
    match kind {
        Cpal::Xrun => StreamKind::Underrun,
        Cpal::DeviceNotAvailable => StreamKind::DeviceGone,
        Cpal::DeviceChanged => StreamKind::DeviceChanged,
        Cpal::DeviceBusy => StreamKind::DeviceBusy,
        Cpal::StreamInvalidated => StreamKind::Invalidated,
        Cpal::RealtimeDenied => StreamKind::RealtimeDenied,
        Cpal::BackendError => StreamKind::Backend,
        _ => StreamKind::Other,
    }
}

impl From<SampleFormat> for SampleType {
    fn from(format: SampleFormat) -> Self {
        match format {
            SampleFormat::F32 => SampleType::F32,
            SampleFormat::I16 => SampleType::I16,
            SampleFormat::U16 => SampleType::U16,
            _ => SampleType::Other,
        }
    }
}

#[cfg(test)]
mod tests;
