//! `synth.<folder>`: each file in a folder of the home folder as a value,
//! `synth.instruments.lead` for `instruments/lead.lua`, run through
//! `require` on first read and kept.

use std::path::PathBuf;

use mlua::{Lua, Table, Value};

use super::{field, home, Error, ErrorKind};

/// The table a folder is read through, for each of [`home::FOLDERS`].
pub(super) fn tables(lua: &Lua, home: Option<PathBuf>) -> mlua::Result<Vec<(String, Table)>> {
    home::FOLDERS
        .iter()
        .map(|folder| Ok((module(folder), table(lua, folder, home.clone())?)))
        .collect()
}

/// The name a folder's table is loaded under: `synth.instruments`.
pub(super) fn module(folder: &str) -> String {
    format!("synth.{folder}")
}

fn table(lua: &Lua, folder: &'static str, home: Option<PathBuf>) -> mlua::Result<Table> {
    let files = lua.create_table()?;
    let index = lua.create_function(move |lua, (files, name): (Table, Value)| {
        let name = name.to_string()?;
        let have = home::names(home.as_deref(), folder);
        if !have.contains(&name) {
            let one = folder.strip_suffix('s').unwrap_or(folder);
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
