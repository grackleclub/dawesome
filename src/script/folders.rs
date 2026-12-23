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

/// The folder of palettes.
const THEME: &str = "theme";
/// A palette's backgrounds: `primary` the frame's, `secondary` a raised box's.
const SURFACE: &str = "surface";

/// A theme's colors, each an empty table whose metatable keeps the color
/// and names it `palette.<key>`, so that settings.lua is written back as
/// `palette.primary`, not `"blue"`, and a swapped theme still moves it.
fn palette(lua: &Lua, theme: &str, value: Value) -> mlua::Result<Value> {
    match value {
        Value::Table(colors) => {
            let palette = tagged(lua, theme, &colors, "")?;
            // settings read `palette.surface.primary`, which a theme may leave
            // unset, as `default` does; without `surface` that would not run
            if palette.get::<Value>(SURFACE)?.is_nil() {
                palette.set(SURFACE, lua.create_table()?)?;
            }
            Ok(Value::Table(palette))
        }
        value => Ok(value),
    }
}

/// `colors`, each tagged, a nested table such as `surface` by its path:
/// `palette.surface.primary`. A color that does not read fails here, named
/// by its theme and path, before any setting uses it.
fn tagged(lua: &Lua, theme: &str, colors: &Table, prefix: &str) -> mlua::Result<Table> {
    let out = lua.create_table()?;
    for pair in colors.pairs::<Value, Value>() {
        let (key, color) = pair?;
        let path = format!("{prefix}{}", key.to_string()?);
        if let Value::Table(nested) = &color {
            out.set(key, tagged(lua, theme, nested, &format!("{path}."))?)?;
            continue;
        }
        let reads = match &color {
            Value::Integer(index) => (0..=255).contains(index),
            Value::String(text) => super::config::color_reads(&text.to_string_lossy()),
            _ => false,
        };
        if !reads {
            let error = Error::from(ErrorKind::ThemeColor {
                theme: theme.to_string(),
                key: path,
                got: color
                    .to_string()
                    .unwrap_or_else(|_| color.type_name().to_string()),
            });
            return Err(mlua::Error::external(error));
        }
        let meta = lua.create_table()?;
        meta.set(field::CONSTANT, format!("palette.{path}"))?;
        meta.set(field::COLOR, color)?;
        meta.set(field::THEME, theme)?;
        let tagged = lua.create_table()?;
        tagged.set_metatable(Some(meta))?;
        out.set(key, tagged)?;
    }
    Ok(out)
}

fn files(lua: &Lua, folder: &'static str, home: Option<PathBuf>) -> mlua::Result<Table> {
    let files = lua.create_table()?;
    let index = lua.create_function(move |lua, (files, name): (Table, Value)| {
        let name = name.to_string()?;
        let have = home::names(home.as_deref(), folder);
        // every built-in color names a stock palette, so a home from before
        // theme/ existed still loads; the home's own copy wins
        let stock = home::stock(&format!("{folder}/{name}.lua")).filter(|_| folder == THEME);
        if let (false, Some(source)) = (have.contains(&name), stock) {
            let value: Value = lua
                .load(source)
                .set_name(format!("{folder}/{name}.lua"))
                .eval()?;
            let value = palette(lua, &name, value)?;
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
            value = palette(lua, &name, value)?;
        }
        files.raw_set(name, &value)?;
        Ok(value)
    })?;
    let meta = lua.create_table()?;
    meta.set(field::INDEX, index)?;
    files.set_metatable(Some(meta))?;
    Ok(files)
}
