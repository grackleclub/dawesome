//! Each node's monitors and mute, for a view on another thread.

use crate::graph::Monitor;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

// past every monitor's bit
const MUTED: u8 = 1 << 7;

/// One bit per monitor and one for mute, one cell per node, so a toggle
/// stores without a lock or an allocation.
#[derive(Clone, Debug)]
pub(crate) struct Shown(Arc<[AtomicU8]>);

impl Shown {
    pub(crate) fn new(nodes: usize) -> Self {
        Self((0..nodes).map(|_| AtomicU8::new(0)).collect())
    }

    pub(crate) fn set(&self, node: usize, shown: [bool; Monitor::COUNT]) {
        let bits = shown
            .iter()
            .enumerate()
            .fold(0, |bits, (at, &on)| bits | u8::from(on) << at);
        if let Some(cell) = self.0.get(node) {
            let muted = cell.load(Ordering::Relaxed) & MUTED;
            cell.store(bits | muted, Ordering::Relaxed);
        }
    }

    pub(crate) fn set_muted(&self, node: usize, muted: bool) {
        if let Some(cell) = self.0.get(node) {
            let shown = cell.load(Ordering::Relaxed) & !MUTED;
            cell.store(shown | (u8::from(muted) * MUTED), Ordering::Relaxed);
        }
    }

    /// False for a node it does not have.
    pub(crate) fn muted(&self, node: usize) -> bool {
        self.0
            .get(node)
            .is_some_and(|cell| cell.load(Ordering::Relaxed) & MUTED != 0)
    }

    /// Copy every node's mute into `out`.
    pub(crate) fn read_muted(&self, out: &mut Vec<bool>) {
        out.clear();
        out.extend((0..self.0.len()).map(|node| self.muted(node)));
    }

    /// By `Monitor as usize`; none for a node it does not have.
    pub(crate) fn get(&self, node: usize) -> [bool; Monitor::COUNT] {
        let bits = self
            .0
            .get(node)
            .map_or(0, |cell| cell.load(Ordering::Relaxed));
        core::array::from_fn(|at| bits & 1 << at != 0)
    }

    pub(crate) fn read(&self, out: &mut Vec<[bool; Monitor::COUNT]>) {
        out.clear();
        out.extend((0..self.0.len()).map(|node| self.get(node)));
    }
}

#[cfg(test)]
mod tests;
