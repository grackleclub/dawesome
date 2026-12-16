//! Everything the audio path needs, split on the one line that matters:
//! `render` is what the callback executes and must never allocate, lock,
//! or block; `device` is the cpal boundary that does all three at setup.
//! Both play [`crate::spec`] data, which `script` bakes.
//!
//! The device's streams: [`crate::output::audio`] and
//! [`crate::input::audio`].

/// A tracing event at `level` and `stream`'s target, `output.audio` or
/// `input.audio`; a callsite's target is fixed, so each stream has its own.
macro_rules! stream_event {
    ($level:expr, $stream:expr, $($rest:tt)+) => {
        match $stream {
            $crate::spec::StreamName::OutputAudio => {
                $crate::log::at!($level, target: "output.audio", $($rest)+)
            }
            $crate::spec::StreamName::InputAudio => {
                $crate::log::at!($level, target: "input.audio", $($rest)+)
            }
        }
    };
}
pub(crate) use stream_event;

pub(crate) mod device;
pub(crate) mod fault;
mod fx;
pub(crate) mod render;
pub(crate) mod timing;
pub(crate) mod watchdog;

pub use device::{Error, Snapshot, Stats, Stream};
pub use fault::{Fault, Faults, Reporter, Stamped, StreamKind};
pub use render::{tee, Feed, Player, Tee};
pub use timing::{timing, Origin, Record, Recorder, Stamp};
pub use watchdog::{Reopen, Running};

/// The callback's render step, for `benches/` only: a bench links the
/// crate from outside, so it sees only what is public.
#[doc(hidden)]
pub mod bench {
    use super::render::{fill as render_fill, Feed, Player};
    use crate::spec::{Event, Freqs, Instrument};

    /// Fills `out` as the audio callback does, returning the frames written.
    pub fn fill(out: &mut [f32], channels: usize, player: &mut Player) -> u32 {
        render_fill(out, channels, player).frames
    }

    /// A player fed from a ring, as the TUI's is.
    pub fn live(
        instruments: Vec<Instrument>,
        freqs: Freqs,
        events: rtrb::Consumer<Event>,
        sample_rate: f32,
    ) -> Player {
        Player::new(
            Feed::Live {
                instruments,
                events: vec![events],
            },
            freqs,
            sample_rate,
        )
    }
}
