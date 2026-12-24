//! A Lua effect the audio callback calls once per sample, in a Lua state of
//! its own.
//!
//! The file returns `daw.dsp(make, params)`. `make(rate, params)` runs once
//! here, at build, and returns the per-sample function; whatever it keeps
//! between calls lives in `make`'s locals.
//!
//! Three guards hold once [`Live::build`] returns:
//!
//! - the JIT is off, so the same code costs the same on every call and an
//!   instruction hook can interrupt it
//! - the collector is stopped and the memory limit is what the state held
//!   after setup, so an allocation is refused before the allocator is called
//! - the hook raises once the callback's budget is spent, which ends a call
//!   that would not have returned
//!
//! A refusal still allocates once, for the error itself. After any
//! [`Stopped`] the effect is spent: its state may be half written.
//!
//! An error and an allocation cannot be told apart: reporting an error
//! allocates, so under the limit both arrive as Lua's out-of-memory error.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};

use mlua::{Function, HookTriggers, Lua, LuaOptions, StdLib, Table, Value, VmState};

use crate::audio::{Effect, Link, Stopped};

/// Instructions between two looks at the clock.
const HOOK_EVERY: u32 = 1000;

/// How long a file and its `make` may take to set up.
const SETUP: Duration = Duration::from_secs(1);

/// Calls made before the memory limit is set, so the Lua stack has already
/// grown to what a call needs.
const WARM_CALLS: usize = 64;

/// What user code sees. No `pcall` or `coroutine`, which could catch the
/// budget's error, and no `string`, whose patterns can run long inside one
/// instruction.
const GLOBALS: [&str; 9] = [
    "pairs", "ipairs", "next", "type", "select", "tonumber", "assert", "error", "unpack",
];
const LIBRARIES: [&str; 2] = ["math", "bit"];

/// Why a file is not an effect.
#[derive(Debug, thiserror::Error)]
pub enum BuildError {
    /// the file, or its `make`, failed or returned the wrong thing
    #[error(transparent)]
    Lua(#[from] mlua::Error),
    /// the file and its `make` were still running after a second
    #[error("setup did not finish")]
    Slow,
    #[error("the JIT would not turn off")]
    JitOn,
}

struct Live {
    next: Function,
    /// ns after `epoch` when the hook starts raising
    deadline: Arc<AtomicU64>,
    over: Arc<AtomicBool>,
    epoch: Instant,
    spent: Option<Stopped>,
    // dropped last, after the function it owns
    _lua: Lua,
}

impl Live {
    /// Runs `source` and its `make`, then sets the guards.
    fn build(source: &str, name: &str, rate: f32) -> Result<Self, BuildError> {
        Self::build_within(source, name, rate, SETUP)
    }

    fn build_within(
        source: &str,
        name: &str,
        rate: f32,
        setup: Duration,
    ) -> Result<Self, BuildError> {
        let lua = Lua::new_with(
            StdLib::MATH | StdLib::BIT | StdLib::JIT,
            LuaOptions::default(),
        )?;
        let on: bool = lua
            .load("jit.off() jit.flush() return (jit.status())")
            .eval()?;
        if on {
            return Err(BuildError::JitOn);
        }

        let epoch = Instant::now();
        let deadline = Arc::new(AtomicU64::new(u64::MAX));
        let over = Arc::new(AtomicBool::new(false));
        let (hook_deadline, hook_over) = (Arc::clone(&deadline), Arc::clone(&over));
        lua.set_hook(
            HookTriggers::new().every_nth_instruction(HOOK_EVERY),
            move |_, _| {
                if since(epoch) < hook_deadline.load(Relaxed) {
                    return Ok(VmState::Continue);
                }
                hook_over.store(true, Relaxed);
                // an empty String holds no allocation
                Err(mlua::Error::RuntimeError(String::new()))
            },
        )?;

        deadline.store(since(epoch).saturating_add(nanos(setup)), Relaxed);
        let made = make(&lua, source, name, rate);
        if over.load(Relaxed) {
            return Err(BuildError::Slow);
        }
        let next = made?;
        deadline.store(u64::MAX, Relaxed);

        lua.gc_collect()?;
        lua.gc_collect()?;
        lua.gc_stop();
        lua.set_memory_limit(lua.used_memory())?;

        Ok(Self {
            next,
            deadline,
            over,
            epoch,
            spent: None,
            _lua: lua,
        })
    }
}

impl Effect for Live {
    fn arm(&mut self, budget: Duration) {
        let end = since(self.epoch).saturating_add(nanos(budget));
        self.deadline.store(end, Relaxed);
    }

    fn next(&mut self, x: f32) -> Result<f32, Stopped> {
        if let Some(stopped) = self.spent {
            return Err(stopped);
        }
        let stopped = match self.next.call::<f32>(x) {
            Ok(y) if y.is_finite() => return Ok(y),
            Ok(_) => Stopped::NonFinite,
            Err(_) if self.over.load(Relaxed) => Stopped::OverBudget,
            Err(mlua::Error::FromLuaConversionError { .. }) => Stopped::NotANumber,
            Err(_) => Stopped::Raised,
        };
        self.spent = Some(stopped);
        Err(stopped)
    }
}

/// The effect the file `source` returns, ready for the audio callback.
/// `name` is what Lua calls the file in its errors.
pub fn effect(source: &str, name: &str, rate: f32) -> Result<Box<dyn Effect>, BuildError> {
    effect_of(source, name, rate)
}

// `links` has a local named `effect`
fn effect_of(source: &str, name: &str, rate: f32) -> Result<Box<dyn Effect>, BuildError> {
    Ok(Box::new(Live::build(source, name, rate)?))
}

/// A scene's effects, built for the audio callback at `rate`.
pub fn links(effects: Vec<crate::spec::Effect>, rate: f32) -> Result<Vec<Link>, BuildError> {
    effects
        .into_iter()
        .map(|effect| match effect {
            crate::spec::Effect::Filter(filter) => Ok(Link::Filter(filter)),
            crate::spec::Effect::Script(script) => {
                effect_of(&script.source, &script.name, rate).map(Link::Custom)
            }
        })
        .collect()
}

/// The per-sample function of the effect `source` returns, with fresh
/// state and a stack already grown by [`WARM_CALLS`] calls.
fn make(lua: &Lua, source: &str, name: &str, rate: f32) -> mlua::Result<Function> {
    let (make, params): (Function, Value) = lua
        .load(source)
        .set_name(name)
        .set_environment(environment(lua)?)
        .call(())?;
    let warm: Function = make.call((rate, &params))?;
    for n in 0..WARM_CALLS {
        // an impulse, then a ramp: both the loud and the quiet branches
        let x = if n == 0 {
            1.0
        } else {
            n as f32 / WARM_CALLS as f32 - 0.5
        };
        warm.call::<Value>(x)?;
    }
    make.call((rate, params))
}

fn environment(lua: &Lua) -> mlua::Result<Table> {
    let globals = lua.globals();
    let env = lua.create_table()?;
    for name in GLOBALS.iter().chain(&LIBRARIES) {
        env.set(*name, globals.get::<Value>(*name)?)?;
    }
    let daw = lua.create_table()?;
    let dsp =
        lua.create_function(|_, (make, params): (Function, Option<Table>)| Ok((make, params)))?;
    daw.set("dsp", dsp)?;
    env.set("daw", daw)?;
    Ok(env)
}

fn since(epoch: Instant) -> u64 {
    nanos(epoch.elapsed())
}

fn nanos(time: Duration) -> u64 {
    u64::try_from(time.as_nanos()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests;
