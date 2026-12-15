//! `synth.wave` and the like: each file in a folder of the home folder as a value,
//! `synth.instrument.lead` for `instruments/lead.lua`, run through
//! `require` on first read and kept.

use std::path::PathBuf;

use mlua::{Lua, Table, Value};

use super::{field, home, Error, ErrorKind};

/// Each of [`home::FOLDERS`] by the name it shares: `wave` is the table
/// `waves/` is read through.
pub(super) fn table(lua: &Lua, home: Option<PathBuf>) -> mlua::Result<Table> {
    let out = lua.create_table()?;
    for folder in home::FOLDERS {
        out.set(home::value(folder), files(lua, folder, home.clone())?)?;
    }
    Ok(out)
}

/// Fails on a file of the home folder that a builder's own field hides,
/// as `tunings/equal.lua` behind `synth.tuning.equal`.
pub(super) fn shadowed(synth: &Table, home: Option<&std::path::Path>) -> mlua::Result<()> {
    let Some(home) = home else {
        return Ok(());
    };
    for folder in home::FOLDERS {
        let value = home::value(folder);
        let Ok(values) = synth.get::<Table>(value) else {
            continue;
        };
        for name in home::names(Some(home), folder) {
            if values.raw_get::<Value>(name.as_str())?.is_nil() {
                continue;
            }
            let error = Error::from(ErrorKind::ShadowedFile {
                file: format!("{folder}/{name}.lua"),
                value: value.to_string(),
                name,
            });
            return Err(mlua::Error::external(error));
        }
    }
    Ok(())
}

fn files(lua: &Lua, folder: &'static str, home: Option<PathBuf>) -> mlua::Result<Table> {
    let files = lua.create_table()?;
    let index = lua.create_function(move |lua, (files, name): (Table, Value)| {
        let name = name.to_string()?;
        let have = home::names(home.as_deref(), folder);
        if !have.contains(&name) {
            let one = home::value(folder);
            let stock = home::stock_path(&format!("{folder}/{name}")).map(str::to_string);
            let error = Error::from(ErrorKind::NoFile {
                kind: one.to_string(),
                name,
                folder: folder.to_string(),
                have,
                stock,
            });
            return Err(mlua::Error::external(
                error.made_at(super::user_site(lua).as_deref()),
            ));
        }
        let require: mlua::Function = lua.globals().get(field::REQUIRE)?;
        let value: Value = require.call(format!("{folder}.{name}"))?;
        files.raw_set(name, &value)?;
        Ok(value)
    })?;
    let meta = lua.create_table()?;
    meta.set(field::INDEX, index)?;
    files.set_metatable(Some(meta))?;
    Ok(files)
}
