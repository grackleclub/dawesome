//! `settings.lua` written from the options in `lua/config/options.lua`, by
//! name: each setting the user set live, every other one commented out
//! with its default and comment. The LuaLS definition file comes from the
//! same options.

use std::collections::BTreeMap;

use super::{field, Error, ErrorKind};
use crate::spec::Setting;

/// Every option at its default.
const OPTIONS: &str = include_str!("../../../lua/config/options.lua");
pub(super) const OPTIONS_NAME: &str = "config/options.lua (built in)";

/// The class `settings.lua` returns, as the definition file names it.
const CLASS: &str = "daw.Config";

/// What heads the settings' part of `.meta.lua`.
const META_HEADER: &str = "-- settings.lua";

const HEADER: [&str; 2] = [
    "-- Optional settings for this machine, evaluated when program starts.",
    "-- Uncomment a line to change it; a commented line shows the default.",
];

/// A string, number, boolean, or constant as Lua source: `%q` for a
/// string, for a number the fewest digits that read back to it, and a
/// constant by the path its metatable records. The schema has already rejected anything
/// else, and any number that is not finite.
const LITERAL: &str = include_str!("../../../lua/config/literal.lua");

/// The built-in file run in `lua`, as a list of options by name.
pub(super) fn options(lua: &mlua::Lua) -> Result<mlua::Table, Error> {
    options_of(lua, OPTIONS)
}

/// `source`, shaped as the built-in file is, as a list of options by name.
pub(super) fn options_of(lua: &mlua::Lua, source: &str) -> Result<mlua::Table, Error> {
    super::super::sandbox::chunk(lua, source, OPTIONS_NAME)
        .and_then(mlua::chunk::Chunk::eval)
        .and_then(|plain: mlua::Table| super::source::rows(lua, &plain))
        .map_err(|source| ErrorKind::Run {
            name: OPTIONS_NAME.to_string(),
            source: super::super::error::trimmed(source),
        })
        .map_err(Error::from)
}

/// Whether `table` holds options, or a user's settings for them, rather
/// than being one value: a constant on `daw` carries a metatable.
pub(super) fn nested(table: &mlua::Table) -> bool {
    table.metatable().is_none()
}

/// Whether `table` holds options, not a list of values such as a
/// `{ width, height }` default or a list of constants.
pub(super) fn holds_options(table: &mlua::Table) -> mlua::Result<bool> {
    Ok(match table.raw_get::<mlua::Value>(1)? {
        mlua::Value::Integer(_) | mlua::Value::Number(_) => false,
        // an option is a table with no metatable; a constant has one
        mlua::Value::Table(first) => nested(&first),
        _ => true,
    })
}

/// The table of options an option holds, if it holds them.
pub(super) fn inner(option: &mlua::Table) -> mlua::Result<Option<mlua::Table>> {
    Ok(match option.get::<mlua::Value>(2)? {
        mlua::Value::Table(inner) if nested(&inner) && holds_options(&inner)? => Some(inner),
        _ => None,
    })
}

/// Removes from `table`, a user's settings, every key `options` does not
/// hold, appending the path of each value removed, a table by its leaves.
pub(super) fn prune(
    options: &mlua::Table,
    table: &mlua::Table,
    prefix: &str,
    dropped: &mut Vec<String>,
) -> mlua::Result<()> {
    let mut known = BTreeMap::new();
    for option in options.sequence_values::<mlua::Table>() {
        let option = option?;
        known.insert(option.get::<String>(1)?, inner(&option)?);
    }
    let mut gone = Vec::new();
    for pair in table.pairs::<mlua::Value, mlua::Value>() {
        let (key, value) = pair?;
        let Some(name) = key
            .as_string()
            .and_then(|s| s.to_str().ok())
            .map(|s| s.to_string())
        else {
            continue;
        };
        let path = format!("{prefix}{name}");
        match (known.get(&name), value) {
            (None, value) => {
                leaves(&value, &path, dropped)?;
                gone.push(name);
            }
            (Some(Some(inner)), mlua::Value::Table(value)) if nested(&value) => {
                prune(inner, &value, &format!("{path}."), dropped)?;
            }
            _ => {}
        }
    }
    for name in gone {
        table.set(name, mlua::Value::Nil)?;
    }
    Ok(())
}

/// Appends the path of each option in `options` that `table`, a user's
/// settings, does not set.
pub(super) fn absent(
    options: &mlua::Table,
    table: &mlua::Table,
    prefix: &str,
    out: &mut Vec<String>,
) -> mlua::Result<()> {
    for option in options.sequence_values::<mlua::Table>() {
        let option = option?;
        let key: String = option.get(1)?;
        let path = format!("{prefix}{key}");
        match (inner(&option)?, table.get::<mlua::Value>(key.as_str())?) {
            (Some(inner), mlua::Value::Table(value)) if nested(&value) => {
                absent(&inner, &value, &format!("{path}."), out)?;
            }
            (Some(inner), mlua::Value::Nil) => every(&inner, &format!("{path}."), out)?,
            (_, mlua::Value::Nil) if unset(&option)? => {}
            (_, mlua::Value::Nil) => out.push(path),
            _ => {}
        }
    }
    Ok(())
}

/// Whether an option's default is no value, as `tui.color`'s: a file
/// cannot lack what has no default.
fn unset(option: &mlua::Table) -> mlua::Result<bool> {
    Ok(option.get::<mlua::Value>(2)?.is_nil())
}

/// Appends the path of every option in `options`.
fn every(options: &mlua::Table, prefix: &str, out: &mut Vec<String>) -> mlua::Result<()> {
    for option in options.sequence_values::<mlua::Table>() {
        let option = option?;
        let path = format!("{prefix}{}", option.get::<String>(1)?);
        match inner(&option)? {
            Some(inner) => every(&inner, &format!("{path}."), out)?,
            None if unset(&option)? => {}
            None => out.push(path),
        }
    }
    Ok(())
}

/// The path of each value in `value`, a table by its leaves.
fn leaves(value: &mlua::Value, path: &str, out: &mut Vec<String>) -> mlua::Result<()> {
    match value {
        mlua::Value::Table(table) if nested(table) && !table.is_empty() => {
            for pair in table.pairs::<mlua::Value, mlua::Value>() {
                let (key, value) = pair?;
                let key = match key.as_string().and_then(|s| s.to_str().ok()) {
                    Some(key) => key.to_string(),
                    None => key.to_string()?,
                };
                leaves(&value, &format!("{path}.{key}"), out)?;
            }
        }
        _ => out.push(path.to_string()),
    }
    Ok(())
}

/// Appends each option's path and its value in `table`, a complete
/// settings table, typed by the option's own type.
pub(super) fn effective(
    literal: &mlua::Function,
    options: &mlua::Table,
    table: &mlua::Table,
    prefix: &str,
    out: &mut Vec<(String, Setting)>,
) -> Result<(), Error> {
    for option in options.sequence_values::<mlua::Table>() {
        let option = option?;
        let key: String = option.get(1)?;
        let path = format!("{prefix}{key}");
        if let Some(inner) = inner(&option)? {
            let table: mlua::Table = table.get(key.as_str())?;
            effective(literal, &inner, &table, &format!("{path}."), out)?;
            continue;
        }
        let ty: String = option.get(3)?;
        let key = key.as_str();
        // an option with no default, as `tui.color`, is no setting until set
        if table.get::<mlua::Value>(key)?.is_nil() && unset(&option)? {
            continue;
        }
        let setting = match ty.as_str() {
            "integer" => Setting::Integer(table.get(key)?),
            "number" => Setting::Number(table.get(key)?),
            "boolean" => Setting::Boolean(table.get(key)?),
            _ => match table.get::<mlua::Value>(key)? {
                mlua::Value::String(text) => Setting::Text(text.to_str()?.to_string()),
                value => Setting::Text(written(literal, value, key)?),
            },
        };
        out.push((path, setting));
    }
    Ok(())
}

/// Each option set to its default, nested as `settings.lua` nests them.
pub(super) fn defaults(lua: &mlua::Lua, options: &mlua::Table) -> mlua::Result<mlua::Table> {
    let table = lua.create_table()?;
    for option in options.sequence_values::<mlua::Table>() {
        let option = option?;
        let key: String = option.get(1)?;
        match inner(&option)? {
            Some(inner) => table.set(key, defaults(lua, &inner)?)?,
            None => table.set(key, option.get::<mlua::Value>(2)?)?,
        }
    }
    Ok(table)
}

pub(super) fn literal(lua: &mlua::Lua) -> mlua::Result<mlua::Function> {
    lua.load(LITERAL).set_name("literal").into_function()
}

/// `value`, the default of the option `key`, as Lua source.
pub(super) fn written(
    literal: &mlua::Function,
    value: mlua::Value,
    key: &str,
) -> Result<String, Error> {
    let text: Option<mlua::LuaString> = literal.call(value)?;
    let text = text.ok_or_else(|| {
        Error::from(ErrorKind::WrongType {
            expected: "a literal",
            got: "a value it cannot write".to_string(),
        })
        .under(super::PathSegment::Field(key.to_string()))
    })?;
    Ok(text.to_str()?.to_string())
}

/// An example, as Lua source, for an option with no default.
pub(super) const EXAMPLE: &str = "example";

/// `settings.lua` with each option in `set`, by path, live as its Lua
/// source; every other one commented out at its default, or at its example
/// when it has none; and `version` live, at the built-in release.
pub(super) fn write(lua: &mlua::Lua, set: &BTreeMap<String, String>) -> Result<String, Error> {
    let mut out = String::new();
    for line in HEADER {
        out.push_str(line);
        out.push('\n');
    }
    out.push('\n');
    out.push_str(&format!("---@type {CLASS}\n"));
    out.push_str("return {\n");
    let literal = literal(lua)?;
    block(&mut out, &literal, &options(lua)?, set, "")?;
    out.push_str("}\n");
    Ok(out)
}

/// The LuaLS definition file: a `---@class` per table of options, each
/// option a `---@field` with its comment.
pub(super) fn meta(lua: &mlua::Lua) -> Result<String, Error> {
    let mut classes = Vec::new();
    class(&options(lua)?, CLASS, &mut classes)?;
    let mut out = String::new();
    out.push_str(META_HEADER);
    out.push('\n');
    for (name, fields) in classes {
        out.push_str(&format!("\n---@class {name}\n"));
        for field in fields {
            out.push_str(&field);
            out.push('\n');
        }
    }
    Ok(out)
}

/// Appends `name`'s class to `classes` after the classes its fields name,
/// each named for its path: `tui.source` in `daw.Config` is
/// `daw.ConfigTuiSource`.
fn class(
    options: &mlua::Table,
    name: &str,
    classes: &mut Vec<(String, Vec<String>)>,
) -> mlua::Result<()> {
    let mut fields = Vec::new();
    for option in options.sequence_values::<mlua::Table>() {
        let option = option?;
        let key: String = option.get(1)?;
        let (kind, comment) = match inner(&option)? {
            Some(inner) => {
                let kind = format!("{name}{}", pascal(&key));
                class(&inner, &kind, classes)?;
                (kind, option.get::<Option<String>>("comment")?)
            }
            _ => (option.get(3)?, Some(option.get(4)?)),
        };
        let comment = comment.map(|c| format!(" {c}")).unwrap_or_default();
        fields.push(format!("---@field {key}? {kind}{comment}"));
    }
    classes.push((name.to_string(), fields));
    Ok(())
}

/// `meter_fall` as `MeterFall`.
fn pascal(key: &str) -> String {
    key.split('_')
        .map(|word| {
            let mut chars = word.chars();
            chars
                .next()
                .map(|first| first.to_uppercase().chain(chars).collect::<String>())
                .unwrap_or_default()
        })
        .collect()
}

fn block(
    out: &mut String,
    literal: &mlua::Function,
    options: &mlua::Table,
    set: &BTreeMap<String, String>,
    prefix: &str,
) -> Result<(), Error> {
    let depth = prefix.matches('.').count() + 1;
    let indent = "\t".repeat(depth);
    for option in options.sequence_values::<mlua::Table>() {
        let option = option?;
        let key: String = option.get(1)?;
        let path = format!("{prefix}{key}");
        let line = match inner(&option)? {
            Some(inner) => {
                let comment = option
                    .get::<Option<String>>("comment")?
                    .map(|comment| format!(" -- {comment}"))
                    .unwrap_or_default();
                out.push_str(&format!("{indent}{key} = {{{comment}\n"));
                block(out, literal, &inner, set, &format!("{path}."))?;
                out.push_str(&format!("{indent}}},\n"));
                continue;
            }
            None if depth == 1 && key == field::VERSION => {
                format!("{key} = {},", written(literal, option.get(2)?, &key)?)
            }
            None if set.contains_key(&path) => format!("{key} = {},", set[&path]),
            None => match option.get::<Option<String>>(EXAMPLE)? {
                Some(example) => format!("-- {key} = {example},"),
                None => format!("-- {key} = {},", written(literal, option.get(2)?, &key)?),
            },
        };
        let comment: String = option.get(4)?;
        out.push_str(&format!("{indent}{line} -- {comment}\n"));
    }
    Ok(())
}
