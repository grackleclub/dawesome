//! `daw.monitor`: the values that name the ways a tree node shows its tap,
//! read back by identity from a list a setting or a scene writes.

use mlua::{Lua, Table, Value};

/// Each monitor's name on `daw.monitor`, in the order the shown flags index
/// them: oscilloscope, spectrograph, gain, tuner.
pub(super) const NAMES: [&str; 4] = ["oscilloscope", "spectrograph", "gain", "tuner"];

/// What a constant's metatable names it by.
const CONSTANT: &str = "constant";

/// The flags `value`, a list of `daw.monitor` values, sets: one per
/// monitor, in `NAMES` order. `Err` names the value that is not one, or
/// `value` itself when it is no list.
pub(super) fn shown(lua: &Lua, value: &Value) -> mlua::Result<Result<[bool; 4], String>> {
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
    let mut shown = [false; 4];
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

/// `daw.monitor`, as `require` loaded it.
fn monitors(lua: &Lua) -> mlua::Result<Table> {
    lua.globals()
        .get::<Table>(super::field::PACKAGE)?
        .get::<Table>(super::field::LOADED)?
        .get(super::module::MONITOR)
}

/// `value` as an error names it: a constant by its path, a string quoted,
/// anything else by its type.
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
