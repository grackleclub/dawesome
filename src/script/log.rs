//! `synth.log` and `print`: what a scene reports while it builds. Every
//! level goes to the log; `info` and above are also diagnostics.

use mlua::serde::DeserializeOptions;
use mlua::{Lua, LuaSerdeExt, MultiValue, Table, Value};

use crate::spec::{Diagnostic, DiagnosticKind, Severity};

const TARGET: &str = "synth::scene";

/// The `synth.log` table: one function per severity.
pub(super) fn table(lua: &Lua) -> mlua::Result<Table> {
    let table = lua.create_table()?;
    for severity in [
        Severity::Debug,
        Severity::Info,
        Severity::Warn,
        Severity::Error,
    ] {
        let log = lua.create_function(move |lua, (message, fields): (String, Option<Table>)| {
            let fields = fields.map(|fields| json(lua, fields)).transpose()?;
            record(lua, severity, message, fields)
        })?;
        table.set(severity.label(), log)?;
    }
    Ok(table)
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

/// Info and above as diagnostics, kept per state until [`logged`] takes
/// them.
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
    if severity < Severity::Info {
        return Ok(());
    }
    let message = match fields.as_ref().and_then(|fields| fields.as_object()) {
        Some(map) if !map.is_empty() => {
            let pairs: Vec<_> = map.iter().map(|(k, v)| format!("{k}={v}")).collect();
            format!("{message} {}", pairs.join(" "))
        }
        _ => message,
    };
    let mut diagnostic = Diagnostic::new(DiagnosticKind::Log(severity), message);
    diagnostic.at = at;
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

/// Everything logged at info and above in `lua` so far, in call order,
/// leaving none behind.
pub(super) fn logged(lua: &Lua) -> Vec<Diagnostic> {
    lua.remove_app_data::<Logged>()
        .map(|logged| logged.0)
        .unwrap_or_default()
}
