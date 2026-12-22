//! The monitors each node shows, published for a view on another thread.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

/// One bit per monitor, one cell per node: the input thread stores a
/// toggle without a lock or an allocation, and a view reads every cell
/// each frame.
#[derive(Clone, Debug)]
pub(crate) struct Published(Arc<[AtomicU8]>);

impl Published {
    /// `nodes` cells, each showing nothing.
    pub(crate) fn new(nodes: usize) -> Self {
        Self((0..nodes).map(|_| AtomicU8::new(0)).collect())
    }

    pub(crate) fn set(&self, node: usize, shown: [bool; 4]) {
        let bits = shown
            .iter()
            .enumerate()
            .fold(0, |bits, (at, &on)| bits | u8::from(on) << at);
        if let Some(cell) = self.0.get(node) {
            cell.store(bits, Ordering::Relaxed);
        }
    }

    /// The monitors `node` shows, indexed by `Monitor as usize`; none for a
    /// node it does not have.
    pub(crate) fn get(&self, node: usize) -> [bool; 4] {
        let bits = self
            .0
            .get(node)
            .map_or(0, |cell| cell.load(Ordering::Relaxed));
        core::array::from_fn(|at| bits & 1 << at != 0)
    }

    /// Copy every node's monitors into `out`, one entry per node.
    pub(crate) fn read(&self, out: &mut Vec<[bool; 4]>) {
        out.clear();
        out.extend((0..self.0.len()).map(|node| self.get(node)));
    }
}

#[cfg(test)]
mod tests;
