//! Lua-defined, Rust-driven synthesizer and sequencer.
//!
//! A scene is a Lua file. [`script`] loads it, checks it, and bakes it into
//! [`spec`] data, which [`audio`] plays on the realtime path. Live, a
//! [`session`] wires [`output`]'s device, the scene, and the ring that
//! carries [`input`]'s note events to the audio callback, and a [`view`]
//! draws it.
//!
//! `mlua` stays in `script`, `cpal` in `audio`'s device, `crossterm` in
//! `view` and [`terminal`], and `spec` names none of them.

extern crate alloc;

mod approx;
pub mod audio;
pub mod env;
pub mod input;
pub mod install;
pub mod log;
pub mod output;
pub mod release;
pub mod script;
pub mod session;
pub mod spec;
pub mod terminal;
pub mod update;
pub mod view;

/// A spawned child holds a copy of every open descriptor until it execs,
/// which keeps a socket alive past its close. A test that spawns holds
/// this shared; a test that needs a close to take effect holds it alone.
#[cfg(all(test, unix))]
mod spawn {
    use std::sync::{PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

    static LOCK: RwLock<()> = RwLock::new(());

    pub(crate) fn spawning() -> RwLockReadGuard<'static, ()> {
        LOCK.read().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn closing() -> RwLockWriteGuard<'static, ()> {
        LOCK.write().unwrap_or_else(PoisonError::into_inner)
    }
}
