//! What synth writes, by medium, as `output.*` names it.
//!
//! [`audio`] is the output device and the stream the player renders into;
//! its cpal code lives in `audio`'s device, beside the input's.

pub use crate::audio::device::output as audio;
