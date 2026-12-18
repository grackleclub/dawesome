//! `settings.lua` written from the ordered list of options in
//! `lua/config/options.lua`: each setting the user set live, every other
//! one commented out with its default and comment. The LuaLS definition
//! file comes from the same list.

use std::collections::BTreeMap;

use super::{field, Error, ErrorKind};

/// Every option, in the order the file presents them.
const OPTIONS: &str = include_str!("../../../lua/config/options.lua");
pub(super) const OPTIONS_NAME: &str = "config/options.lua (built in)";

/// The class `settings.lua` returns, as the definition file names it.
const CLASS: &str = "synth.Config";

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

/// What a user's file sets: literals, and tables of them.
#[derive(Debug, PartialEq)]
pub(super) enum Set {
    Literal(String),
    Table(BTreeMap<String, Set>),
}

/// The options list, run in `lua`.
pub(super) fn options(lua: &mlua::Lua) -> Result<mlua::Table, Error> {
    super::super::sandbox::chunk(lua, OPTIONS, OPTIONS_NAME)
        .and_then(mlua::chunk::Chunk::eval)
        .map_err(|source| ErrorKind::Run {
            name: OPTIONS_NAME.to_string(),
            source: super::super::error::trimmed(source),
        })
        .map_err(Error::from)
}

/// Whether `table` holds options, or a user's settings for them, rather
/// than being one value: a constant on `synth` carries a metatable.
pub(super) fn nested(table: &mlua::Table) -> bool {
    table.metatable().is_none()
}

/// The table of options an option holds, if it holds them.
fn inner(option: &mlua::Table) -> mlua::Result<Option<mlua::Table>> {
    Ok(match option.get::<mlua::Value>(2)? {
        mlua::Value::Table(inner) if nested(&inner) => Some(inner),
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
            (_, mlua::Value::Nil) => out.push(path),
            _ => {}
        }
    }
    Ok(())
}

/// Appends the path of every option in `options`.
fn every(options: &mlua::Table, prefix: &str, out: &mut Vec<String>) -> mlua::Result<()> {
    for option in options.sequence_values::<mlua::Table>() {
        let option = option?;
        let path = format!("{prefix}{}", option.get::<String>(1)?);
        match inner(&option)? {
            Some(inner) => every(&inner, &format!("{path}."), out)?,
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

/// Each option set to its default, nested as `settings.lua` nests them.
pub(super) fn defaults(lua: &mlua::Lua, options: &mlua::Table) -> mlua::Result<mlua::Table> {
    let table = lua.create_table()?;
    for option in options.sequence_values::<mlua::Table>() {
        let option = option?;
        let key: String = option.get(1)?;
        match inner(&option)? {
            Some(inner) => table.set(key, defaults(lua, &inner)?)?,
            None if code(&option)? => {
                let source = format!("return {}", option.get::<String>(2)?);
                let value: mlua::Value =
                    super::super::sandbox::chunk(lua, &source, OPTIONS_NAME)?.eval()?;
                table.set(key, value)?;
            }
            None => table.set(key, option.get::<mlua::Value>(2)?)?,
        }
    }
    Ok(table)
}

/// Whether `option` holds its default as Lua source.
fn code(option: &mlua::Table) -> mlua::Result<bool> {
    Ok(option.get::<Option<bool>>("code")?.unwrap_or(false))
}

/// Everything `table` sets, as literals written by `lua`. `name` names the
/// file in errors.
pub(super) fn values(
    lua: &mlua::Lua,
    table: &mlua::Table,
    name: &str,
) -> Result<BTreeMap<String, Set>, Error> {
    collect(&literal(lua)?, table, name)
}

fn literal(lua: &mlua::Lua) -> mlua::Result<mlua::Function> {
    lua.load(LITERAL).set_name("literal").into_function()
}

fn refused(name: &str) -> Error {
    ErrorKind::ConfigRebuild {
        name: name.to_string(),
    }
    .into()
}

fn collect(
    literal: &mlua::Function,
    table: &mlua::Table,
    name: &str,
) -> Result<BTreeMap<String, Set>, Error> {
    let mut set = BTreeMap::new();
    for pair in table.pairs::<mlua::Value, mlua::Value>() {
        let (key, value) = pair?;
        // the schema ignores array entries, and so does loading
        let Some(key) = key.as_string().and_then(|s| s.to_str().ok()) else {
            continue;
        };
        let value = match value {
            mlua::Value::Table(inner) if nested(&inner) => {
                Set::Table(collect(literal, &inner, name)?)
            }
            other => Set::Literal(written(literal, other, name)?),
        };
        set.insert(key.to_string(), value);
    }
    Ok(set)
}

fn written(literal: &mlua::Function, value: mlua::Value, name: &str) -> Result<String, Error> {
    let text: Option<mlua::LuaString> = literal.call(value)?;
    Ok(text.ok_or_else(|| refused(name))?.to_str()?.to_string())
}

/// `settings.lua` with `set` live and every other option commented out at
/// its default. `version` is always live, at the
/// built-in release. A value with no option to hold it fails, naming
/// `name`.
pub(super) fn write(
    lua: &mlua::Lua,
    set: BTreeMap<String, Set>,
    name: &str,
) -> Result<String, Error> {
    let mut out = String::new();
    for line in HEADER {
        out.push_str(line);
        out.push('\n');
    }
    out.push_str(&format!("---@type {CLASS}\n"));
    out.push_str("return {\n");
    let literal = literal(lua)?;
    block(&mut out, &literal, &options(lua)?, set, 1, name)?;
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
/// each named for its path: `tui.source` in `synth.Config` is
/// `synth.ConfigTuiSource`.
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

/// `meter_latency` as `MeterLatency`.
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
    mut set: BTreeMap<String, Set>,
    depth: usize,
    name: &str,
) -> Result<(), Error> {
    let indent = "\t".repeat(depth);
    for option in options.sequence_values::<mlua::Table>() {
        let option = option?;
        let key: String = option.get(1)?;
        let line = match (inner(&option)?, set.remove(&key)) {
            (Some(inner), set) => {
                let set = match set {
                    Some(Set::Table(set)) => set,
                    None => BTreeMap::new(),
                    Some(Set::Literal(_)) => return Err(refused(name)),
                };
                let comment = option
                    .get::<Option<String>>("comment")?
                    .map(|comment| format!(" -- {comment}"))
                    .unwrap_or_default();
                out.push_str(&format!("{indent}{key} = {{{comment}\n"));
                block(out, literal, &inner, set, depth + 1, name)?;
                out.push_str(&format!("{indent}}},\n"));
                continue;
            }
            (_, Some(Set::Table(_))) => return Err(refused(name)),
            (_, Some(Set::Literal(value))) => format!("{key} = {value},"),
            (None, None) if depth == 1 && key == field::VERSION => {
                format!("{key} = {},", written(literal, option.get(2)?, name)?)
            }
            (_, None) if code(&option)? => format!("-- {key} = {},", option.get::<String>(2)?),
            (_, None) => format!("-- {key} = {},", written(literal, option.get(2)?, name)?),
        };
        let comment: String = option.get(4)?;
        out.push_str(&format!("{indent}{line} -- {comment}\n"));
    }
    if set.is_empty() {
        Ok(())
    } else {
        Err(refused(name))
    }
}
