//! `lua/config/options.lua` read and written. The file is shaped as
//! settings.lua is, each default where a user would set it:
//!
//! ```lua
//! log = {
//!     rows = 4,
//!     rows_type = "integer",
//!     rows_comment = "events the log pane shows at once",
//! },
//! log_comment = "the diagnostics pane's log",
//! ```
//!
//! A key with a `_type` is an option; a table without one is a group of
//! them. Lua keeps no order of keys, so everything read or written here
//! goes by name.

use std::collections::{BTreeMap, BTreeSet};

use super::write::{self, EXAMPLE};
use super::{field, Error};

const TYPE: &str = "_type";
const COMMENT: &str = "_comment";
const EXAMPLE_OF: &str = "_example";

/// What a key says about another, so no option may end in one.
const SUFFIXES: [&str; 3] = [TYPE, COMMENT, EXAMPLE_OF];

const HEADER: [&str; 6] = [
    "-- Every settings.lua option at its default, shaped as settings.lua is.",
    "-- Beside each `key`: `key_type`, its LuaLS type; `key_comment`, what the",
    "-- file says of it; and `key_example`, shown where it has no default. A",
    "-- table with no `_type` is a group of options, and its class is named",
    "-- for its path: `tui.source` is daw.ConfigTuiSource.",
    "-- `mise run settings:promote` writes this file from a home's settings.lua.",
];

/// `plain`, the file's table, as a list of options by name: an option is
/// `{ key, default, type, comment, example = }`, and a group
/// `{ key, { ...options }, comment = }`.
pub(super) fn rows(lua: &mlua::Lua, plain: &mlua::Table) -> mlua::Result<mlua::Table> {
    let mut names = BTreeSet::new();
    for pair in plain.pairs::<String, mlua::Value>() {
        let (key, _) = pair?;
        let name = SUFFIXES
            .iter()
            .find_map(|suffix| key.strip_suffix(suffix))
            .unwrap_or(&key);
        names.insert(name.to_string());
    }
    let list = lua.create_table()?;
    for name in names {
        let about = |suffix: &str| plain.get::<Option<String>>(format!("{name}{suffix}"));
        let row = lua.create_table()?;
        row.raw_set(1, name.as_str())?;
        match (about(TYPE)?, plain.get::<mlua::Value>(name.as_str())?) {
            (Some(ty), value) => {
                row.raw_set(2, value)?;
                row.raw_set(3, ty)?;
                row.raw_set(4, about(COMMENT)?)?;
                row.set(EXAMPLE, about(EXAMPLE_OF)?)?;
            }
            (None, mlua::Value::Table(group)) => {
                row.raw_set(2, rows(lua, &group)?)?;
                row.set("comment", about(COMMENT)?)?;
            }
            (None, _) => {
                return Err(mlua::Error::runtime(format!(
                    "{name} has no {name}{TYPE} and is no group"
                )))
            }
        }
        list.raw_push(row)?;
    }
    Ok(list)
}

/// The file with each option in `set`, by path, at that Lua source, and
/// every other one at its default. Stylua has the last word on layout.
pub(super) fn source(lua: &mlua::Lua, set: &BTreeMap<String, String>) -> Result<String, Error> {
    written(lua, &write::options(lua)?, set)
}

/// [`source`] for `options`, a list of them by name.
pub(super) fn written(
    lua: &mlua::Lua,
    options: &mlua::Table,
    set: &BTreeMap<String, String>,
) -> Result<String, Error> {
    let mut out = String::new();
    for line in HEADER {
        out.push_str(line);
        out.push('\n');
    }
    out.push_str("\nreturn {\n");
    let literal = write::literal(lua)?;
    group(&mut out, lua, &literal, options, set, "")?;
    out.push_str("}\n");
    Ok(out)
}

fn group(
    out: &mut String,
    lua: &mlua::Lua,
    literal: &mlua::Function,
    options: &mlua::Table,
    set: &BTreeMap<String, String>,
    prefix: &str,
) -> Result<(), Error> {
    let indent = "\t".repeat(prefix.matches('.').count() + 1);
    let quoted = |text: String| {
        let text = mlua::Value::String(lua.create_string(&text)?);
        write::written(literal, text, "")
    };
    let mut line = |key: &str, suffix: &str, text: String| {
        out.push_str(&format!("{indent}{key}{suffix} = {text},\n"));
    };
    let mut named = BTreeMap::new();
    for option in options.sequence_values::<mlua::Table>() {
        let option = option?;
        named.insert(option.get::<String>(1)?, option);
    }
    for (key, option) in named {
        let path = format!("{prefix}{key}");
        if let Some(inner) = write::inner(&option)? {
            let mut body = String::new();
            group(&mut body, lua, literal, &inner, set, &format!("{path}."))?;
            line(&key, "", format!("{{\n{body}{indent}}}"));
            if let Some(comment) = option.get::<Option<String>>("comment")? {
                line(&key, COMMENT, quoted(comment)?);
            }
            continue;
        }
        let default: mlua::Value = option.get(2)?;
        // the release is the build's to name, never a home's
        let promoted = set.get(&path).filter(|_| path != field::VERSION);
        match (promoted, default) {
            (Some(text), _) => line(&key, "", text.clone()),
            (None, mlua::Value::Nil) => {}
            (None, default) => line(&key, "", write::written(literal, default, &key)?),
        }
        line(&key, TYPE, quoted(option.get(3)?)?);
        line(&key, COMMENT, quoted(option.get(4)?)?);
        if let Some(example) = option.get::<Option<String>>(EXAMPLE)? {
            line(&key, EXAMPLE_OF, quoted(example)?);
        }
    }
    Ok(())
}
