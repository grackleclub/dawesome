//! Errors from a realtime thread, as plain values.
//! Each producer pushes to its own ring, since a ring takes one producer;
//! the formatting and logging UI thread drains them all.

use std::fmt;
use std::io;
use std::time::Instant;

use crate::spec::StreamName;

/// One fault, copied out of the thread it happened on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Fault {
    /// the driver reported an error on the output.audio stream
    OutputAudio(StreamKind),
    /// the driver reported an underrun, with what the counters said then
    Underrun {
        stream: StreamName,
        /// frames in that stream's most recent callback
        buffer: u32,
        /// underruns since that stream's last clean callback, this one included
        streak: u32,
        last_callback_us: u32,
    },
    /// a callback ran past its deadline
    Overrun {
        stream: StreamName,
        used_us: u32,
        budget_us: u32,
    },
    /// a live event found its ring full and was not played
    Dropped,
    /// output.audio frames found its tee full
    OutputAudioTeeDropped { frames: u64 },
    /// the driver reported an error on the input.audio stream, or could
    /// not open it, which leaves the session without one
    InputAudio(StreamKind),
    /// timing records found their ring full
    TimingDropped { records: u64 },
    /// input.audio frames found its tee full
    InputAudioTeeDropped { frames: u64 },
    /// reading input.keyboard failed, which ends the session
    InputKeyboard(io::ErrorKind),
}

/// What kind of stream error the driver reported.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum StreamKind {
    Underrun,
    DeviceGone,
    DeviceChanged,
    DeviceBusy,
    Invalidated,
    RealtimeDenied,
    Backend,
    Other,
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::OutputAudio(kind) => write!(f, "output.audio: {kind}"),
            Self::Underrun { stream, .. } => write!(f, "{} underrun", stream.name()),
            Self::Overrun {
                stream,
                used_us,
                budget_us,
            } => write!(f, "{} overrun {used_us} of {budget_us} µs", stream.name()),
            Self::Dropped => f.write_str("event dropped, queue full"),
            Self::OutputAudioTeeDropped { frames } => {
                write!(f, "output.audio tee dropped {frames} frames")
            }
            Self::TimingDropped { records } => write!(f, "timing dropped {records} records"),
            Self::InputAudio(kind) => write!(f, "input.audio: {kind}"),
            Self::InputAudioTeeDropped { frames } => {
                write!(f, "input.audio tee dropped {frames} frames")
            }
            Self::InputKeyboard(kind) => write!(f, "input.keyboard: {kind}"),
        }
    }
}

impl fmt::Display for StreamKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Underrun => "underrun",
            Self::DeviceGone => "device gone",
            Self::DeviceChanged => "device changed",
            Self::DeviceBusy => "device busy",
            Self::Invalidated => "stream invalidated",
            Self::RealtimeDenied => "realtime denied",
            Self::Backend => "backend error",
            Self::Other => "stream error",
        })
    }
}

impl Fault {
    /// An error is something heard, or our own callback over its budget:
    /// an underrun, an overrun, a lost event, or lost input that may feed
    /// the output.
    pub fn level(&self) -> tracing::Level {
        match self {
            Self::Underrun { .. }
            | Self::Overrun { .. }
            | Self::Dropped
            | Self::InputAudioTeeDropped { .. } => tracing::Level::ERROR,
            Self::OutputAudio(_)
            | Self::InputAudio(_)
            | Self::OutputAudioTeeDropped { .. }
            | Self::TimingDropped { .. }
            | Self::InputKeyboard(_) => tracing::Level::WARN,
        }
    }
}

/// Every fault logs, unthrottled. Counts and times are fields, never in
/// the message.
fn emit(fault: Fault, device: &str) {
    use crate::log::at;
    let level = fault.level();
    match fault {
        Fault::Underrun {
            stream,
            buffer,
            streak,
            last_callback_us,
        } => super::stream_event!(
            level,
            stream,
            device,
            buffer,
            streak,
            last_callback_ms = us_ms(last_callback_us),
            "underrun",
        ),
        Fault::Overrun {
            stream,
            used_us,
            budget_us,
        } => super::stream_event!(
            level,
            stream,
            device,
            actual_ms = us_ms(used_us),
            budget_ms = us_ms(budget_us),
            "overrun",
        ),
        Fault::OutputAudio(kind) => at!(level, target: "output.audio", device, "{kind}"),
        Fault::InputAudio(kind) => at!(level, target: "input.audio", device, "{kind}"),
        Fault::Dropped => at!(level, target: "output.audio", device, "event dropped, queue full"),
        Fault::InputAudioTeeDropped { frames } => {
            at!(level, target: "input.audio", device, frames, "tee dropped")
        }
        Fault::OutputAudioTeeDropped { frames } => {
            at!(level, target: "output.audio", device, frames, "tee dropped")
        }
        Fault::TimingDropped { records } => {
            at!(level, target: "output.audio", device, records, "timing dropped")
        }
        Fault::InputKeyboard(kind) => at!(
            level,
            target: "input.keyboard",
            error = %io::Error::from(kind),
            "read failed"
        ),
    }
}

/// µs as ms, which a log field carries to three decimals.
pub(crate) fn us_ms(us: u32) -> f64 {
    f64::from(us) / 1000.0
}

/// A duration as ms, to the µs.
pub(crate) fn ms(duration: std::time::Duration) -> f64 {
    duration.as_micros() as f64 / 1000.0
}

/// A fault and when it was pushed, so faults from different rings can be
/// put back in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamped {
    pub at: Instant,
    pub fault: Fault,
}

/// One producer's end of a fault ring.
pub struct Reporter(rtrb::Producer<Stamped>);

impl Reporter {
    /// Push `fault`, stamped now. A full ring loses the record, never the
    /// count, which `Stats` keeps apart.
    pub fn push(&mut self, fault: Fault) {
        let _ = self.0.push(Stamped {
            at: Instant::now(),
            fault,
        });
    }

    /// Faults that fit before the ring is full.
    pub fn slots(&self) -> usize {
        self.0.slots()
    }
}

/// The reading end of every fault ring, for the thread that logs them.
pub struct Faults {
    capacity: usize,
    /// the audio device, which each audio fault names
    pub(crate) device: String,
    rings: Vec<rtrb::Consumer<Stamped>>,
    /// faults from every ring, sorted before they are logged
    drained: Vec<Stamped>,
    last: Option<Stamped>,
}

impl Faults {
    /// Each ring made by [`Faults::ring`] holds `capacity` faults.
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            device: String::new(),
            rings: Vec::new(),
            drained: Vec::new(),
            last: None,
        }
    }

    /// A new ring for one producer, read by [`Faults::drain`].
    pub fn ring(&mut self) -> Reporter {
        let (tx, rx) = rtrb::RingBuffer::new(self.capacity);
        self.rings.push(rx);
        Reporter(tx)
    }

    /// Log every fault waiting in every ring, oldest first. Faults with
    /// equal stamps keep the order they were drained in, ring by ring, and
    /// the last of them drained is the last shown.
    pub fn drain(&mut self) {
        for ring in &mut self.rings {
            while let Ok(stamped) = ring.pop() {
                self.drained.push(stamped);
            }
        }
        // stable, so equal stamps stay in drain order
        self.drained.sort_by_key(|stamped| stamped.at);
        for stamped in self.drained.drain(..) {
            emit(stamped.fault, &self.device);
            // a fault stamped before one already shown may be pushed after
            // that one was drained
            if self.last.is_none_or(|last| last.at <= stamped.at) {
                self.last = Some(stamped);
            }
        }
    }

    /// The most recent fault drained.
    pub fn last(&self) -> Option<Fault> {
        self.last.map(|stamped| stamped.fault)
    }
}

#[cfg(test)]
mod tests;
