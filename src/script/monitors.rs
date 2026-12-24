//! `daw.monitor`, read back by identity from a setting's or scene's list.

use crate::graph::Monitor;
use mlua::{Lua, Table, Value};

/// In the order the shown flags index them.
pub(super) const NAMES: [&str; Monitor::COUNT] =
    ["oscilloscope", "spectrum", "peak", "peak_history", "tuner"];

const CONSTANT: &str = "constant";

/// The flags a list of `daw.monitor` values sets. `Err` names the value
/// that is not one, or `value` itself when it is no list.
pub(super) fn shown(
    lua: &Lua,
    value: &Value,
) -> mlua::Result<Result<[bool; Monitor::COUNT], String>> {
    let Value::Table(list) = value else {
        return Ok(Err(named(value)?));
    };
    if list.metatable().is_some() {
        return Ok(Err(named(value)?));
    }
    // only a list: a key that is no index would be read past
    for pair in list.pairs::<Value, Value>() {
        let (key, _) = pair?;
        let index = match key {
            Value::Integer(index) => usize::try_from(index).ok(),
            _ => None,
        };
        if !index.is_some_and(|index| (1..=list.raw_len()).contains(&index)) {
            return Ok(Err(named(value)?));
        }
    }
    let monitors = monitors(lua)?;
    let mut shown = [false; Monitor::COUNT];
    for item in list.sequence_values::<Value>() {
        let item = item?;
        let mut at = None;
        for (i, name) in NAMES.iter().enumerate() {
            if monitors.get::<Value>(*name)? == item {
                at = Some(i);
            }
        }
        match at {
            Some(i) => shown[i] = true,
            None => return Ok(Err(named(&item)?)),
        }
    }
    Ok(Ok(shown))
}

fn monitors(lua: &Lua) -> mlua::Result<Table> {
    lua.globals()
        .get::<Table>(super::field::PACKAGE)?
        .get::<Table>(super::field::LOADED)?
        .get(super::module::MONITOR)
}

/// A constant by its path, a string quoted, anything else by its type.
pub(super) fn named(value: &Value) -> mlua::Result<String> {
    Ok(match value {
        Value::Table(table) => match table.metatable() {
            Some(meta) => match meta.get::<Option<String>>(CONSTANT)? {
                Some(constant) => constant,
                None => "a table".to_string(),
            },
            None => "a table".to_string(),
        },
        Value::String(text) => format!("{:?}", text.to_string_lossy()),
        Value::Integer(n) => n.to_string(),
        Value::Number(n) => n.to_string(),
        other => format!("a {}", other.type_name()),
    })
}

#[cfg(test)]
mod tests;
