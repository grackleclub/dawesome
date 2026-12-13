//! `synth.custom`: every file in the custom folder as a value,
//! `synth.custom.<kind>.<file>`, run on first access and kept.

use std::path::{Path, PathBuf};

use mlua::{Lua, Table, Value};

use super::{field, sandbox, Error, KINDS};

/// The `synth.custom` table for the custom folder at `folder`; with none,
/// every kind is empty.
pub(super) fn table(lua: &Lua, folder: Option<PathBuf>) -> mlua::Result<Table> {
    let custom = lua.create_table()?;
    for kind in KINDS {
        let files = lua.create_table()?;
        let dir = folder.as_ref().map(|folder| folder.join(kind));
        let index = lua.create_function(move |lua, (files, name): (Table, Value)| {
            let name = name.to_string()?;
            let value = load(lua, dir.as_deref(), kind, &name)?;
            files.raw_set(name, &value)?;
            Ok(value)
        })?;
        files.set_metatable(Some(index_by(lua, index)?))?;
        custom.raw_set(kind, files)?;
    }
    let unknown = lua.create_function(|lua, (_, kind): (Value, Value)| -> mlua::Result<()> {
        Err(sandbox::at_caller(
            lua,
            format!(
                "no custom kind '{}'; have {}",
                kind.to_string()?,
                KINDS.join(", ")
            ),
        ))
    })?;
    custom.set_metatable(Some(index_by(lua, unknown)?))?;
    Ok(custom)
}

/// A metatable whose `__index` is `index`.
fn index_by(lua: &Lua, index: mlua::Function) -> mlua::Result<Table> {
    let meta = lua.create_table()?;
    meta.set(field::INDEX, index)?;
    Ok(meta)
}

/// What `kind/name.lua` (or `kind/name/init.lua`) in `dir` returns.
fn load(lua: &Lua, dir: Option<&Path>, kind: &str, name: &str) -> mlua::Result<Value> {
    let have = dir.map(names).transpose()?.unwrap_or_default();
    let found = match dir {
        Some(dir) if have.iter().any(|have| have == name) => {
            super::find(dir, Path::new(name), &mut String::new())?
        }
        _ => None,
    };
    let Some((path, source)) = found else {
        let have = match have.is_empty() {
            true => "none".to_string(),
            false => have.join(", "),
        };
        let one = kind.strip_suffix('s').unwrap_or(kind);
        return Err(sandbox::at_caller(
            lua,
            format!("no {one} '{name}'; have {have}"),
        ));
    };
    super::wrapped(lua, &path, source)?.call::<Value>(())
}

/// The definition file for the custom folder at `folder`: a field on each
/// kind's class per file and nothing else, so a misspelled name is an
/// undefined field in the editor.
pub(super) fn definitions(folder: &Path) -> Result<String, Error> {
    let lua = Lua::new();
    super::lua_register(&lua, None, Some(folder.to_path_buf()))?;
    let loaded: Table = lua
        .globals()
        .get::<Table>(field::PACKAGE)?
        .get(field::LOADED)?;
    let custom: Table = loaded.get(super::module::CUSTOM)?;
    let mut out = String::from(
        "---@meta\n\
         -- The files in the custom folder, for the language server. \
         `synth custom` rewrites this file.\n",
    );
    for kind in KINDS {
        out.push_str(&format!(
            "\n---@class synth.custom.{kind}\nlocal {kind} = {{}}\n"
        ));
        let files: Table = custom.raw_get(kind)?;
        for name in names(&folder.join(kind))? {
            let identifier =
                !name.starts_with(|ch: char| ch.is_ascii_digit()) && !name.contains('-');
            let field = match identifier {
                true => format!(".{name}"),
                false => format!("[\"{name}\"]"),
            };
            if let Some(class) = class(kind, || files.get(name.as_str())) {
                out.push_str(&format!("---@type {class}\n"));
            }
            out.push_str(&format!("{kind}{field} = require(\"{kind}.{name}\")\n"));
        }
    }
    Ok(out)
}

/// The type a file of `kind` returning `value` declares. `None` for a
/// function, whose own signature the language server reads through
/// `require`.
fn class(kind: &str, value: impl FnOnce() -> mlua::Result<Value>) -> Option<String> {
    // a device file is written by synth, and need not run
    if kind == "devices" {
        return Some("synth.Device".to_string());
    }
    let any = Some("any".to_string());
    match value() {
        Ok(Value::Table(table)) => match super::structure::kind(&table) {
            Ok(Some(stamped)) => {
                let mut chars = stamped.chars();
                let first = chars.next()?.to_ascii_uppercase();
                Some(format!("synth.{first}{}", chars.as_str()))
            }
            _ => any,
        },
        Ok(Value::Function(_)) if kind == "tunings" => Some("synth.Tuning".to_string()),
        Ok(Value::Function(_)) => None,
        // a file that fails to load is reported when a scene reads it
        _ => any,
    }
}

/// The names of the files in `dir`, sorted: each `name.lua`, and each
/// `name/` holding an `init.lua`. Only names a scene can reach are kept.
fn names(dir: &Path) -> mlua::Result<Vec<String>> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => {
            return Err(mlua::Error::external(format!(
                "reading {}: {error}",
                dir.display()
            )))
        }
    };
    let mut names: Vec<String> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter_map(|path| {
            let lua = path.extension().is_some_and(|ext| ext == "lua");
            let stem = match (lua, path.join("init.lua").is_file()) {
                (true, _) => path.file_stem(),
                (false, true) => path.file_name(),
                (false, false) => None,
            }?;
            stem.to_str().map(str::to_string)
        })
        .filter(|name| super::module_path(name).is_some_and(|path| path.iter().count() == 1))
        .collect();
    names.sort();
    names.dedup();
    Ok(names)
}
