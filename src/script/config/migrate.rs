//! Renamed and removed options and values, carried over when an older `config.lua` is
//! loaded or rebuilt. The list is Lua's, in `lua/config/migrations.lua`; this only
//! applies it.

use super::{Error, ErrorKind};

const MIGRATIONS: &str = include_str!("../../../lua/config/migrations.lua");
pub(super) const MIGRATIONS_NAME: &str = "config/migrations.lua (built in)";

/// The list of changes, run in `lua`.
pub(super) fn list(lua: &mlua::Lua) -> Result<mlua::Table, Error> {
    super::super::sandbox::chunk(lua, MIGRATIONS, MIGRATIONS_NAME)
        .and_then(mlua::chunk::Chunk::eval)
        .map_err(|source| ErrorKind::Run {
            name: MIGRATIONS_NAME.to_string(),
            source: super::super::error::trimmed(source),
        })
        .map_err(Error::from)
}

/// Apply to `table`, a user's file, every change in `list` from a release
/// after `since`, in the list's order; with no `since`, every change.
pub(super) fn apply(
    lua: &mlua::Lua,
    list: &mlua::Table,
    table: &mlua::Table,
    since: Option<&semver::Version>,
) -> Result<(), Error> {
    for release in list.sequence_values::<mlua::Table>() {
        let release = release?;
        let text: String = release.get(1)?;
        let version = semver::Version::parse(&text).map_err(|_| refused(&text, "not a version"))?;
        if since.is_some_and(|since| version <= *since) {
            continue;
        }
        let changes: mlua::Table = release.get(2)?;
        for change in changes.sequence_values::<mlua::Table>() {
            one(lua, &change?, table, &text)?;
        }
    }
    Ok(())
}

fn one(
    lua: &mlua::Lua,
    change: &mlua::Table,
    table: &mlua::Table,
    release: &str,
) -> Result<(), Error> {
    let to: mlua::Value = change.get("to")?;
    if let Some(from) = change.get::<Option<String>>("move")? {
        let mlua::Value::String(to) = to else {
            return Err(refused(release, "a move's `to` is not a path"));
        };
        let value = at(table, &from)?;
        if !value.is_nil() {
            set(lua, table, &to.to_str()?, value, release)?;
            set(lua, table, &from, mlua::Value::Nil, release)?;
        }
        return Ok(());
    }
    if let Some(path) = change.get::<Option<String>>("rename")? {
        let from: mlua::Value = change.get("from")?;
        if !from.is_nil() && at(table, &path)?.equals(&from)? {
            set(lua, table, &path, to, release)?;
        }
        return Ok(());
    }
    if let Some(path) = change.get::<Option<String>>("remove")? {
        if !at(table, &path)?.is_nil() {
            set(lua, table, &path, mlua::Value::Nil, release)?;
        }
        return Ok(());
    }
    Err(refused(
        release,
        "a change is not `move`, `rename`, or `remove`",
    ))
}

/// The value at a dotted `path`, or nil where any table on the way is
/// missing.
fn at(table: &mlua::Table, path: &str) -> mlua::Result<mlua::Value> {
    let mut value = mlua::Value::Table(table.clone());
    for key in path.split('.') {
        let mlua::Value::Table(inner) = value else {
            return Ok(mlua::Value::Nil);
        };
        value = inner.get(key)?;
    }
    Ok(value)
}

/// Sets the value at a dotted `path`, making any table on the way that is
/// missing. A value already on the way that is not a table refuses.
fn set(
    lua: &mlua::Lua,
    table: &mlua::Table,
    path: &str,
    value: mlua::Value,
    release: &str,
) -> Result<(), Error> {
    let (parents, last) = path.rsplit_once('.').unwrap_or(("", path));
    let mut inner = table.clone();
    for key in parents.split('.').filter(|key| !key.is_empty()) {
        inner = match inner.get::<mlua::Value>(key)? {
            mlua::Value::Table(next) => next,
            mlua::Value::Nil => {
                let created = lua.create_table()?;
                inner.set(key, &created)?;
                created
            }
            _ => return Err(refused(release, "a path runs through a value")),
        };
    }
    inner.set(last, value)?;
    Ok(())
}

fn refused(release: &str, reason: &'static str) -> Error {
    ErrorKind::Migration {
        release: release.to_string(),
        reason,
    }
    .into()
}
