//! A per-sample processor built outside `audio`, and the summed output's
//! chain of them.
//!
//! An effect may stop: a Lua one that ran past its budget, say. The chain
//! then passes its input on unchanged, and what the effect last added
//! fades out rather than stepping away.

use std::time::{Duration, Instant};

use super::render::{Tally, CLIP};

/// How long the last difference between wet and dry takes to fade.
const FADE: Duration = Duration::from_millis(5);

pub trait Effect: Send {
    /// Starts a callback: the calls it makes share `budget`.
    fn arm(&mut self, budget: Duration);

    /// One sample through. After an `Err`, every call returns it.
    fn next(&mut self, x: f32) -> Result<f32, Stopped>;
}

/// Why an effect stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stopped {
    /// it raised an error or allocated
    Raised,
    /// it returned something that is not a number
    NotANumber,
    /// it was still running when the budget ran out
    OverBudget,
    /// it returned a NaN or an infinity
    NonFinite,
}

/// The effects on the summed output, each fed the one before it.
pub(crate) struct Chain {
    slots: Vec<Slot>,
    /// what one callback's calls may take, all effects together
    budget: Duration,
}

impl Chain {
    pub(crate) fn new(effects: Vec<Box<dyn Effect>>, budget: Duration, sample_rate: f32) -> Self {
        let slots = effects
            .into_iter()
            .map(|effect| Slot::new(effect, sample_rate))
            .collect();
        Self { slots, budget }
    }

    /// Why each effect stopped, in chain order; `None` for one still running.
    pub(crate) fn stopped(&self) -> impl Iterator<Item = Option<Stopped>> + '_ {
        self.slots.iter().map(Slot::stopped)
    }

    /// Runs `out` through every effect in turn. An effect is cut when the
    /// budget runs out during its pass, whichever effect spent it.
    pub(crate) fn apply(&mut self, out: &mut [f32], channels: usize, tally: &mut Tally) {
        if self.slots.is_empty() {
            return;
        }
        let start = Instant::now();
        for slot in &mut self.slots {
            let left = self.budget.saturating_sub(start.elapsed());
            slot.apply(out, channels, tally, left);
        }
    }
}

/// One effect of the chain.
pub(crate) struct Slot {
    effect: Box<dyn Effect>,
    stopped: Option<Stopped>,
    /// wet minus dry at the last sample the effect returned
    offset: f32,
    /// share of `offset` still heard, 1 until the effect stops
    gain: f32,
    /// `gain` lost per sample once it has
    step: f32,
}

impl Slot {
    pub(crate) fn new(effect: Box<dyn Effect>, sample_rate: f32) -> Self {
        Self {
            effect,
            stopped: None,
            offset: 0.0,
            gain: 1.0,
            step: 1.0 / (FADE.as_secs_f32() * sample_rate).max(1.0),
        }
    }

    pub(crate) fn stopped(&self) -> Option<Stopped> {
        self.stopped
    }

    /// Runs `out`'s frames through the effect within `budget`, bounded as
    /// `fill` bounds them. `out` holds one sample laid across each frame's
    /// channels.
    pub(crate) fn apply(
        &mut self,
        out: &mut [f32],
        channels: usize,
        tally: &mut Tally,
        budget: Duration,
    ) {
        if self.stopped.is_some() && self.gain <= 0.0 {
            return;
        }
        if self.stopped.is_none() {
            self.effect.arm(budget);
        }
        for frame in out.chunks_mut(channels) {
            let dry = frame[0];
            if self.stopped.is_none() {
                match self.effect.next(dry) {
                    Ok(wet) => self.offset = wet - dry,
                    Err(stopped) => self.stopped = Some(stopped),
                }
            }
            if self.stopped.is_some() {
                self.gain = (self.gain - self.step).max(0.0);
            }
            let raw = dry + self.offset * self.gain;
            if raw.abs() > CLIP {
                tally.clipped += 1;
            }
            tally.peak = tally.peak.max(raw.abs());
            frame.fill(raw.clamp(-CLIP, CLIP));
        }
    }
}
