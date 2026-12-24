//! The chain of effects on the summed output: the engine's filters and
//! per-sample processors built outside `audio`, in the order the scene
//! lists them.
//!
//! A processor may stop: a Lua one that ran past its budget, say. The chain
//! then passes its input on unchanged, and what it last added fades out
//! rather than stepping away.

use std::time::Duration;

use super::fx::{Lfo, Svf};
use crate::spec::{CutoffMod, Filter, Unit};

/// How long the last difference between wet and dry takes to fade.
const FADE: Duration = Duration::from_millis(5);

/// What one callback's custom effects may take, all together.
pub const BUDGET: Duration = Duration::from_millis(1);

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

/// One effect of a chain, as the player takes it.
pub enum Link {
    Filter(Filter),
    Custom(Box<dyn Effect>),
}

/// The effects on the summed output, each fed the one before it.
pub(crate) struct Chain {
    stages: Vec<Stage>,
    /// what one callback's calls may take, all effects together
    budget: Duration,
}

enum Stage {
    Filter(Swept),
    Custom(Slot),
}

impl Chain {
    pub(crate) fn new(links: Vec<Link>, budget: Duration, sample_rate: f32) -> Self {
        let stages = links
            .into_iter()
            .map(|link| match link {
                Link::Filter(filter) => Stage::Filter(Swept::new(filter, sample_rate)),
                Link::Custom(effect) => Stage::Custom(Slot::new(effect, sample_rate)),
            })
            .collect();
        Self { stages, budget }
    }

    /// Why each effect stopped, in chain order; `None` for one still
    /// running. A filter never stops.
    pub(crate) fn stopped(&self) -> impl Iterator<Item = Option<Stopped>> + '_ {
        self.stages.iter().map(|stage| match stage {
            Stage::Filter(_) => None,
            Stage::Custom(slot) => slot.stopped,
        })
    }

    /// Once per callback. Every running effect gets the same budget, so
    /// the one running when it is spent is cut, and so is each after it.
    pub(crate) fn arm(&mut self) {
        for stage in &mut self.stages {
            if let Stage::Custom(slot) = stage {
                if slot.stopped.is_none() {
                    slot.effect.arm(self.budget);
                }
            }
        }
    }

    /// One sample through every effect in turn.
    #[inline]
    pub(crate) fn next(&mut self, x: f32) -> f32 {
        match self.stages.as_mut_slice() {
            [] => x,
            // the common scene: one filter, kept in the voice loop
            [Stage::Filter(swept)] => swept.next(x),
            _ => self.run(x),
        }
    }

    // out of line, so the two short cases keep the voice loop as it was
    #[inline(never)]
    fn run(&mut self, mut x: f32) -> f32 {
        for stage in &mut self.stages {
            x = match stage {
                Stage::Filter(swept) => swept.next(x),
                Stage::Custom(slot) => slot.next(x),
            };
        }
        x
    }

    // a filter feeds each sample back into the next,
    // so it is where a NaN can persist
    #[cold]
    pub(crate) fn reset(&mut self) {
        for stage in &mut self.stages {
            if let Stage::Filter(swept) = stage {
                swept.filter.reset();
            }
        }
    }

    /// The cutoff of the first filter.
    #[cfg(test)]
    pub(crate) fn cutoff(&self) -> Option<f32> {
        self.stages.iter().find_map(|stage| match stage {
            Stage::Filter(swept) => Some(swept.filter.cutoff()),
            Stage::Custom(_) => None,
        })
    }
}

/// A filter and the LFO moving its cutoff. The LFO is never restarted,
/// since no single note owns a filter every voice runs through.
struct Swept {
    filter: Svf,
    sweep: Option<Sweep>,
}

struct Sweep {
    lfo: Lfo,
    spec: CutoffMod,
    /// Hz, as the scene wrote it
    base: f32,
}

impl Swept {
    fn new(mut filter: Filter, sample_rate: f32) -> Self {
        let sweep = filter.cutoff_mod.take().map(|spec| Sweep {
            lfo: Lfo::new(spec.lfo.rate, sample_rate),
            spec,
            base: filter.cutoff,
        });
        Self {
            filter: Svf::new(filter, sample_rate),
            sweep,
        }
    }

    #[inline]
    fn next(&mut self, x: f32) -> f32 {
        if let Some(sweep) = &mut self.sweep {
            let along = sweep.spec.lfo.depth * sweep.lfo.next(&sweep.spec.lfo.cycle);
            match sweep.spec.unit {
                Unit::Hz => self.filter.set_cutoff(sweep.base + along),
                Unit::Octaves => self.filter.set_cutoff_octaves(sweep.base, along),
            }
        }
        self.filter.next(x)
    }
}

/// A processor built outside `audio`, and how it leaves once it stops.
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

    pub(crate) fn next(&mut self, dry: f32) -> f32 {
        if self.stopped.is_none() {
            // not the effect's doing, so it is not the effect that stops
            if !dry.is_finite() {
                return dry;
            }
            match self.effect.next(dry) {
                Ok(wet) => {
                    self.offset = wet - dry;
                    return wet;
                }
                Err(stopped) => self.stopped = Some(stopped),
            }
        }
        if self.gain <= 0.0 {
            return dry;
        }
        self.gain = (self.gain - self.step).max(0.0);
        dry + self.offset * self.gain
    }
}
