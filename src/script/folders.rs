//! `daw.wave` and the like: each file in a folder of the home folder as a value,
//! `daw.instrument.lead` for `instrument/lead.lua`, run through
//! `require` on first read and kept.

use std::path::PathBuf;

use mlua::{Lua, Table, Value};

use super::{field, home, Error, ErrorKind};

/// Each of [`home::FOLDERS`], as `wave` for `wave/`.
pub(super) fn table(lua: &Lua, home: Option<PathBuf>) -> mlua::Result<Table> {
    let out = lua.create_table()?;
    for folder in home::FOLDERS {
        out.set(folder, files(lua, folder, home.clone())?)?;
    }
    Ok(out)
}

/// Fails on a file of the home folder that a builder's own field hides,
/// as `tuning/equal.lua` behind `daw.tuning.equal`.
pub(super) fn shadowed(daw: &Table, home: Option<&std::path::Path>) -> mlua::Result<()> {
    let Some(home) = home else {
        return Ok(());
    };
    for folder in home::FOLDERS {
        let Ok(values) = daw.get::<Table>(folder) else {
            continue;
        };
        for name in home::names(Some(home), folder) {
            if values.raw_get::<Value>(name.as_str())?.is_nil() {
                continue;
            }
            let error = Error::from(ErrorKind::ShadowedFile {
                file: format!("{folder}/{name}.lua"),
                value: folder.to_string(),
                name,
            });
            return Err(mlua::Error::external(error));
        }
    }
    Ok(())
}

/// The folder of themes.
const THEME: &str = "theme";

/// A theme, its metatable naming it, so that settings.lua is written back
/// as `daw.theme.<name>` and a role that does not read names its theme.
fn named(lua: &Lua, theme: &str, value: Value) -> mlua::Result<Value> {
    if let Value::Table(table) = &value {
        let meta = lua.create_table()?;
        meta.set(field::CONSTANT, format!("daw.{THEME}.{theme}"))?;
        meta.set(field::THEME, theme)?;
        table.set_metatable(Some(meta))?;
    }
    Ok(value)
}

fn files(lua: &Lua, folder: &'static str, home: Option<PathBuf>) -> mlua::Result<Table> {
    let files = lua.create_table()?;
    let index = lua.create_function(move |lua, (files, name): (Table, Value)| {
        let name = name.to_string()?;
        let have = home::names(home.as_deref(), folder);
        // the built-in settings name a stock theme, so a home from before
        // theme/ existed still loads; the home's own copy wins
        let stock = home::stock(&format!("{folder}/{name}.lua")).filter(|_| folder == THEME);
        if let (false, Some(source)) = (have.contains(&name), stock) {
            let value: Value = lua
                .load(source)
                .set_name(format!("{folder}/{name}.lua"))
                .eval()?;
            let value = named(lua, &name, value)?;
            files.raw_set(name, &value)?;
            return Ok(value);
        }
        if !have.contains(&name) {
            let stock = home::stock_path(&format!("{folder}/{name}")).map(str::to_string);
            let error = Error::from(ErrorKind::NoFile {
                kind: folder.to_string(),
                name,
                have,
                stock,
            });
            return Err(mlua::Error::external(
                error.made_at(super::user_site(lua).as_deref()),
            ));
        }
        let require: mlua::Function = lua.globals().get(field::REQUIRE)?;
        let mut value: Value = require.call(format!("{folder}.{name}"))?;
        if folder == THEME {
            value = named(lua, &name, value)?;
        }
        files.raw_set(name, &value)?;
        Ok(value)
    })?;
    let meta = lua.create_table()?;
    meta.set(field::INDEX, index)?;
    files.set_metatable(Some(meta))?;
    Ok(files)
}
