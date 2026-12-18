//! `synth.log` and `print`: what a scene reports while it builds. Every
//! call is a log event and a diagnostic.

use mlua::{Lua, MultiValue, Table, Value};

use crate::diagnostic::DRAWN;
use crate::spec::{Diagnostic, DiagnosticKind, Severity};

const TARGET: &str = "script";

/// The scene at `path` loaded and baked in `took`. Its target is the
/// scene, not `script`, which is the scene's own logging.
pub fn loaded(path: &std::path::Path, took: std::time::Duration) {
    tracing::debug!(
        target: "scene",
        path = %path.display(),
        load_ms = took.as_micros() as f64 / 1000.0,
        "loaded"
    );
}

const SEVERITIES: [Severity; 4] = [
    Severity::Debug,
    Severity::Info,
    Severity::Warn,
    Severity::Error,
];

/// Where the level constants sit on `synth.log`.
const LEVEL: &str = "level";

/// What a constant's metatable names it by.
const CONSTANT: &str = "constant";

/// The `synth.log` table: one function per severity, and `level`, a
/// constant per severity for `settings.lua`.
pub(super) fn table(lua: &Lua) -> mlua::Result<Table> {
    let table = lua.create_table()?;
    let levels = lua.create_table()?;
    for severity in SEVERITIES {
        let meta = lua.create_table()?;
        meta.set(CONSTANT, constant(severity))?;
        let level = lua.create_table()?;
        level.set_metatable(Some(meta))?;
        levels.set(severity.name(), level)?;
    }
    table.set(LEVEL, levels)?;
    for severity in SEVERITIES {
        let log = lua.create_function(move |lua, (message, fields): (String, Option<Table>)| {
            let fields = fields.map(|fields| json(lua, fields)).transpose()?;
            record(lua, severity, message, fields)
        })?;
        table.set(severity.name(), log)?;
    }
    Ok(table)
}

/// How `settings.lua` names `severity`: `synth.log.level.debug`.
pub(super) fn constant(severity: Severity) -> String {
    format!("synth.log.level.{}", severity.name())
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
        if levels.get::<Value>(severity.name())? == *value {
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
/// every run. A value JSON cannot hold is named, never dropped.
fn json(lua: &Lua, fields: Table) -> mlua::Result<serde_json::Value> {
    value(lua, &Value::Table(fields), &mut Vec::new())
}

/// `value` as JSON: a synth value by its constructor, a function by where
/// it was defined, anything else JSON cannot hold by its type.
fn value(lua: &Lua, value: &Value, open: &mut Vec<Table>) -> mlua::Result<serde_json::Value> {
    use serde_json::Value as Json;
    Ok(match value {
        Value::Nil => Json::Null,
        Value::Boolean(b) => Json::Bool(*b),
        Value::Integer(n) => Json::from(*n),
        Value::Number(n) => match serde_json::Number::from_f64(*n) {
            Some(n) => Json::Number(n),
            None => Json::String(value.type_name().to_string()),
        },
        Value::String(s) => Json::String(s.to_string_lossy()),
        Value::Function(function) => Json::String(defined(lua, function)),
        Value::Table(table) => {
            if let Some(label) = made(table)? {
                return Ok(Json::String(label));
            }
            // a table inside itself
            if open.contains(table) {
                return Ok(Json::String(value.type_name().to_string()));
            }
            open.push(table.clone());
            let json = plain(lua, table, open)?;
            open.pop();
            json
        }
        other => Json::String(other.type_name().to_string()),
    })
}

/// A plain table: a sequence as an array, any other as an object.
fn plain(lua: &Lua, table: &Table, open: &mut Vec<Table>) -> mlua::Result<serde_json::Value> {
    let mut pairs = Vec::new();
    for pair in table.pairs::<Value, Value>() {
        let (key, inner) = pair?;
        pairs.push((key, value(lua, &inner, open)?));
    }
    let len = table.raw_len();
    let indexed = |key: &Value| matches!(key, Value::Integer(i) if (1..=len as i64).contains(i));
    if len == 0 || pairs.len() != len || !pairs.iter().all(|(key, _)| indexed(key)) {
        return Ok(object(pairs_of(pairs)));
    }
    let mut items = vec![serde_json::Value::Null; len];
    for (key, inner) in pairs {
        if let Value::Integer(i) = key {
            items[i as usize - 1] = inner;
        }
    }
    Ok(serde_json::Value::Array(items))
}

fn pairs_of(pairs: Vec<(Value, serde_json::Value)>) -> Vec<(String, serde_json::Value)> {
    pairs
        .into_iter()
        .map(|(key, inner)| {
            let key = match &key {
                Value::String(s) => s.to_string_lossy(),
                Value::Integer(n) => n.to_string(),
                Value::Number(n) => n.to_string(),
                other => other.type_name().to_string(),
            };
            (key, inner)
        })
        .collect()
}

fn object(mut pairs: Vec<(String, serde_json::Value)>) -> serde_json::Value {
    pairs.sort_by(|(a, _), (b, _)| a.cmp(b));
    serde_json::Value::Object(pairs.into_iter().collect())
}

/// How a synth value was made, as errors name its constructor:
/// `synth.instrument({…})`. `None` for a table no constructor stamped.
fn made(table: &Table) -> mlua::Result<Option<String>> {
    let Some(meta) = table.metatable() else {
        return Ok(None);
    };
    if let Some(constant) = meta.get::<Option<String>>(CONSTANT)? {
        return Ok(Some(constant));
    }
    let Some(kind) = super::structure::kind(table)? else {
        return Ok(None);
    };
    Ok(Some(match kind.as_str() {
        "rest" => "synth.rest".to_string(),
        "note" => "instrument:note(…)".to_string(),
        "filter" => match table.raw_get::<Option<String>>(super::field::KIND)? {
            Some(filter) => format!("synth.filter.{filter}({{…}})"),
            None => super::error::constructor(&kind),
        },
        _ => super::error::constructor(&kind),
    }))
}

/// `function lick.lua:12`: where a Lua function was defined; a C function
/// has no line to give.
fn defined(lua: &Lua, function: &mlua::Function) -> String {
    let info = function.info();
    match (info.what, info.line_defined) {
        ("Lua", Some(line)) => {
            let file = super::chunk(lua, info.source.as_deref(), info.short_src.as_deref());
            format!("function {file}:{line}")
        }
        _ => "function".to_string(),
    }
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
    let mut diagnostic = Diagnostic::new(DiagnosticKind::Log { severity, message });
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
        Severity::Warn => tracing::warn!(name: DRAWN, target: TARGET, at, fields, "{message}"),
        Severity::Error => tracing::error!(name: DRAWN, target: TARGET, at, fields, "{message}"),
    }
}

/// Everything logged in `lua` so far, in call order, leaving none behind.
pub(super) fn logged(lua: &Lua) -> Vec<Diagnostic> {
    lua.remove_app_data::<Logged>()
        .map(|logged| logged.0)
        .unwrap_or_default()
}
