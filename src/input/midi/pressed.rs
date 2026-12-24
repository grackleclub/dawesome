//! The notes held on each MIDI input, written from the ports' callback
//! threads and read by the view.

use std::sync::atomic::{AtomicU32, Ordering};

use crate::input::keyboard::{Held, HELD};
use crate::spec::Event;

const NOTES: usize = 128;

/// Per input, each note's press stamp, 0 while up. A later press stamps
/// higher, so the view can list notes newest first without a lock.
pub(crate) struct Pressed {
    inputs: Box<[[AtomicU32; NOTES]]>,
    next: AtomicU32,
}

impl Pressed {
    /// One record per scene MIDI input.
    pub(crate) fn new(inputs: usize) -> Self {
        Self {
            inputs: (0..inputs)
                .map(|_| std::array::from_fn(|_| AtomicU32::new(0)))
                .collect(),
            next: AtomicU32::new(1),
        }
    }

    /// Notes `event` on `input`; anything but a note on or off is ignored.
    pub(crate) fn note(&self, input: usize, event: Event) {
        let (note, stamp) = match event {
            Event::NoteOn { note, .. } => (note, self.next.fetch_add(1, Ordering::Relaxed)),
            Event::NoteOff { note, .. } => (note, 0),
            _ => return,
        };
        let Some(notes) = self.inputs.get(input) else {
            return;
        };
        if let Some(at) = notes.get(usize::from(note)) {
            at.store(stamp, Ordering::Relaxed);
        }
    }

    /// Every note `input` holds: bit `n` set while note `n` is down.
    pub(crate) fn down(&self, input: usize) -> u128 {
        let Some(notes) = self.inputs.get(input) else {
            return 0;
        };
        let held = notes.iter().enumerate();
        held.filter(|(_, stamp)| stamp.load(Ordering::Relaxed) != 0)
            .fold(0, |down, (note, _)| down | 1 << note)
    }

    /// What `input` holds, newest first, with no key.
    pub(crate) fn held(&self, input: usize) -> Held {
        let mut held = Held::default();
        let Some(notes) = self.inputs.get(input) else {
            return held;
        };
        let mut down = [(0u32, 0u8); NOTES];
        for (note, stamp) in notes.iter().enumerate() {
            let stamp = stamp.load(Ordering::Relaxed);
            if stamp != 0 {
                down[held.total] = (stamp, note as u8);
                held.total += 1;
            }
        }
        let down = &mut down[..held.total];
        down.sort_unstable_by_key(|&(stamp, _)| std::cmp::Reverse(stamp));
        for (at, &(_, note)) in held.notes.iter_mut().zip(down.iter()) {
            *at = (' ', note);
            held.len += 1;
        }
        debug_assert!(held.len <= HELD);
        held
    }
}

#[cfg(test)]
mod tests;
