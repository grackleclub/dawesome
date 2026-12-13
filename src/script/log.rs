//! `synth.log` and `print`: what a scene reports while it builds. Every
//! call is a log event and a diagnostic.

use mlua::serde::DeserializeOptions;
use mlua::{Lua, LuaSerdeExt, MultiValue, Table, Value};

use crate::spec::{Diagnostic, DiagnosticKind, Severity};

const TARGET: &str = "synth::scene";

const SEVERITIES: [Severity; 4] = [
    Severity::Debug,
    Severity::Info,
    Severity::Warn,
    Severity::Error,
];

/// Where the level constants sit on `synth.log`.
const LEVEL: &str = "level";

/// The `synth.log` table: one function per severity, and `level`, a
/// constant per severity for `config.lua`.
pub(super) fn table(lua: &Lua) -> mlua::Result<Table> {
    let table = lua.create_table()?;
    let levels = lua.create_table()?;
    for severity in SEVERITIES {
        let meta = lua.create_table()?;
        meta.set("constant", constant(severity))?;
        let level = lua.create_table()?;
        level.set_metatable(Some(meta))?;
        levels.set(severity.label(), level)?;
    }
    table.set(LEVEL, levels)?;
    for severity in SEVERITIES {
        let log = lua.create_function(move |lua, (message, fields): (String, Option<Table>)| {
            let fields = fields.map(|fields| json(lua, fields)).transpose()?;
            record(lua, severity, message, fields)
        })?;
        table.set(severity.label(), log)?;
    }
    Ok(table)
}

/// How `config.lua` names `severity`: `synth.log.level.debug`.
pub(super) fn constant(severity: Severity) -> String {
    format!("synth.log.level.{}", severity.label())
}

/// The severity whose `synth.log.level` constant is `value`, the very
/// table; `None` for any other value.
pub(super) fn level(lua: &Lua, value: &Value) -> mlua::Result<Option<Severity>> {
    let loaded: Table = lua
        .globals()
        .get::<Table>(super::field::PACKAGE)?
        .get(super::field::LOADED)?;
    let levels: Table = loaded.get::<Table>(super::module::LOG)?.get(LEVEL)?;
    for severity in SEVERITIES {
        if levels.get::<Value>(severity.label())? == *value {
            return Ok(Some(severity));
        }
    }
    Ok(None)
}

/// `print`: `synth.log.info` of its arguments joined by tabs, as Lua's own
/// are. Never stdout, which the TUI draws over.
pub(super) fn print(lua: &Lua, args: MultiValue) -> mlua::Result<()> {
    let parts = args
        .into_iter()
        .map(|value| value.to_string())
        .collect::<mlua::Result<Vec<_>>>()?;
    record(lua, Severity::Info, parts.join("\t"), None)
}

/// `fields` as a JSON object, keys sorted so a message reads the same
/// every run. Functions and other values JSON cannot hold are left out.
fn json(lua: &Lua, fields: Table) -> mlua::Result<serde_json::Value> {
    let options = DeserializeOptions::new().deny_unsupported_types(false);
    let value: serde_json::Value = lua.from_value_with(Value::Table(fields), options)?;
    Ok(match value {
        serde_json::Value::Object(map) => {
            let mut pairs: Vec<_> = map.into_iter().collect();
            pairs.sort_by(|(a, _), (b, _)| a.cmp(b));
            serde_json::Value::Object(pairs.into_iter().collect())
        }
        other => other,
    })
}

/// Each call as a diagnostic, kept per state until [`logged`] takes them.
#[derive(Default)]
struct Logged(Vec<Diagnostic>);

fn record(
    lua: &Lua,
    severity: Severity,
    message: String,
    fields: Option<serde_json::Value>,
) -> mlua::Result<()> {
    // level 0 is the Rust function, 1 whoever called it
    let at = super::at(lua, 1);
    emit(severity, &message, at.as_deref(), fields.as_ref());
    let mut diagnostic = Diagnostic::new(DiagnosticKind::Log(severity), message);
    diagnostic.at = at;
    if let Some(serde_json::Value::Object(map)) = fields {
        diagnostic.fields = map.into_iter().collect();
    }
    if lua.app_data_ref::<Logged>().is_none() {
        lua.set_app_data(Logged::default());
    }
    if let Some(mut logged) = lua.app_data_mut::<Logged>() {
        logged.0.push(diagnostic);
    }
    Ok(())
}

/// One tracing event at `severity`; a callsite's level is fixed, so each
/// level has its own.
fn emit(severity: Severity, message: &str, at: Option<&str>, fields: Option<&serde_json::Value>) {
    let fields = fields.map(tracing::field::display);
    match severity {
        Severity::Debug => tracing::debug!(target: TARGET, at, fields, "{message}"),
        Severity::Info => tracing::info!(target: TARGET, at, fields, "{message}"),
        Severity::Warn => tracing::warn!(target: TARGET, at, fields, "{message}"),
        Severity::Error => tracing::error!(target: TARGET, at, fields, "{message}"),
    }
}

/// Everything logged in `lua` so far, in call order, leaving none behind.
pub(super) fn logged(lua: &Lua) -> Vec<Diagnostic> {
    lua.remove_app_data::<Logged>()
        .map(|logged| logged.0)
        .unwrap_or_default()
}
