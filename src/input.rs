//! Inputs: keyboard, midi, audio.
//!
//! `keyboard` turns key presses into note events. A layout is Lua's,
//! checked into a `Keymap` by `script`; this module reads keys against it
//! and hands each `Event` back to the session, which pushes it into the
//! ring the audio callback reads.
//!
//! `midi` does the same for MIDI messages, on each device's own thread
//! and ring.
//!
//! [`audio`] is hardware device input.

pub mod audio;
pub(crate) mod keyboard;
pub(crate) mod midi;

pub use keyboard::Gating;
