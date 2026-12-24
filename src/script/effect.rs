//! One entry of the scene's `effects`: a filter table, read as
//! [`filter`](super::filter) reads it, or a `daw.dsp` value, read as the
//! text of the file that made it.

use mlua::FromLua;

use crate::spec::{BakeConfig, Effect, EffectReport, Script, ScriptReport};

use super::error::{At, EffectProblem};
use super::filter::FilterSpec;
use super::live::{self, BuildError};
use super::{chunks, structure, Error, ErrorKind};

const DSP: &str = "dsp";

pub(super) fn read(
    lua: &mlua::Lua,
    table: mlua::Table,
    sample_rate: u32,
    bake: &BakeConfig,
) -> Result<(Effect, EffectReport), Error> {
    if structure::kind(&table)?.as_deref() == Some(DSP) {
        return script(lua, &table, sample_rate);
    }
    let spec = FilterSpec::from_lua(mlua::Value::Table(table), lua)?;
    let (filter, report) = spec.bake(sample_rate, bake)?;
    Ok((Effect::Filter(filter), EffectReport::Filter(report)))
}

/// Builds the effect once and drops it, so a file that cannot run on the
/// audio thread fails here, where `check` reports it.
fn script(
    lua: &mlua::Lua,
    table: &mlua::Table,
    sample_rate: u32,
) -> Result<(Effect, EffectReport), Error> {
    let at = structure::made_at(table)?.unwrap_or_default();
    // a file that tail-calls `daw.dsp` is stamped with its path,
    // any other with its chunk name
    let path = chunks::path_of(lua, &At::parse(&at).file);
    let name = chunks::id(lua, std::path::Path::new(&path));
    let problem = |problem| {
        Error::from(ErrorKind::Effect {
            file: name.clone(),
            problem,
        })
    };
    let source = std::fs::read_to_string(&path).map_err(|_| problem(EffectProblem::Unreadable))?;
    match live::effect(&source, &name, sample_rate as f32) {
        Ok(_) => {}
        Err(BuildError::Lua(error)) => return Err(error.into()),
        Err(BuildError::Slow) => return Err(problem(EffectProblem::Slow)),
        Err(BuildError::JitOn) => return Err(problem(EffectProblem::JitOn)),
    }
    let report = ScriptReport {
        name: name.clone(),
        diagnostics: Vec::new(),
    };
    Ok((
        Effect::Script(Script { name, source }),
        EffectReport::Script(report),
    ))
}
