//! settings.lua brought up to date by writing it again from the values it
//! loads as: each option the user set live with their value, every other
//! one commented out at its default, as `dawesome edit settings` writes it.

use std::collections::BTreeMap;
use std::path::Path;

use super::{
    lacking, lua, older, resolve, run, since, source, unversioned, write, Error, ErrorKind,
};

/// What became of a user's settings.
#[derive(Debug)]
pub(crate) enum Rewritten {
    /// it names every option this version has
    Current,
    /// the file written again, naming `added`, the options it lacked
    Updated { text: String, added: Vec<String> },
    /// it sets these keys this version has no option for, by path
    Dropped(Vec<String>),
    /// it cannot be written again safely
    Refused(Refusal),
}

/// Why settings.lua cannot be written again safely.
#[derive(Debug, Clone, thiserror::Error)]
#[non_exhaustive]
pub enum Refusal {
    /// it does not load, as it is
    #[error("it does not load")]
    Invalid(#[source] Error),
    /// this user cannot write it
    #[error("it is not writable")]
    Unwritable,
    /// a value it sets, by path, has no Lua literal
    #[error("{path} is set to a value that cannot be written")]
    Value { path: String },
    /// written again, it would not load
    #[error("written again, it would not load")]
    Broken(#[source] Error),
    /// written again, it would load other values
    #[error("written again, it would not load the same")]
    Mismatch,
    /// written again, it would still lack an option or name an older
    /// release
    #[error("written again, it would still be out of date")]
    Incomplete,
}

/// `source`, named `name`, written again when it lacks an option.
pub(crate) fn rewrite(source: &str, name: &str, home: Option<&Path>) -> Result<Rewritten, Error> {
    let lua = lua(home)?;
    let loaded = run(&lua, source, name).and_then(|user| {
        since(&user, name)?;
        Ok(user)
    });
    let user = match loaded {
        Ok(user) => user,
        Err(error) => return Ok(Rewritten::Refused(invalid(error))),
    };
    let mut dropped = Vec::new();
    write::prune(&write::options(&lua)?, &user, "", &mut dropped)?;
    if !dropped.is_empty() {
        dropped.sort();
        return Ok(Rewritten::Dropped(dropped));
    }
    let Some(lacking) = lacking(source, name, home)? else {
        return Ok(Rewritten::Current);
    };
    if let Err(error) = resolve(Some((source, name)), home) {
        return Ok(Rewritten::Refused(invalid(error)));
    }
    let literal = write::literal(&lua)?;
    let mut set = BTreeMap::new();
    let options = write::options(&lua)?;
    if let Err(refusal) = values(&literal, &options, &user, "", &mut set)? {
        return Ok(Rewritten::Refused(refusal));
    }
    let text = write::write(&lua, &set)?;
    Ok(match verified(source, &text, name, home)? {
        Ok(()) => Rewritten::Updated {
            text,
            added: lacking.options,
        },
        Err(refusal) => Rewritten::Refused(refusal),
    })
}

/// `lua/config/options.lua` with each value `source`, a settings.lua named
/// `name`, sets as that option's default. Its `version` is left as built.
pub(crate) fn promote(
    source: &str,
    name: &str,
    home: Option<&Path>,
) -> Result<Result<String, Refusal>, Error> {
    let lua = lua(home)?;
    let user = match run(&lua, source, name) {
        Ok(user) => user,
        Err(error) => return Ok(Err(invalid(error))),
    };
    if let Err(error) = resolve(Some((source, name)), home) {
        return Ok(Err(invalid(error)));
    }
    let literal = write::literal(&lua)?;
    let mut set = BTreeMap::new();
    if let Err(refusal) = values(&literal, &write::options(&lua)?, &user, "", &mut set)? {
        return Ok(Err(refusal));
    }
    Ok(Ok(source::source(&lua, &set)?))
}

/// [`Refusal::Invalid`], for `error`: for an outdated file, its own
/// fault, not the advice to sync that this refusal would contradict.
fn invalid(error: Error) -> Refusal {
    Refusal::Invalid(match error.kind() {
        ErrorKind::ConfigOutdated { source, .. } => (**source).clone(),
        _ => error,
    })
}

/// Adds to `set`, by path, each option `user` sets, as a Lua literal.
fn values(
    literal: &mlua::Function,
    options: &mlua::Table,
    user: &mlua::Table,
    prefix: &str,
    set: &mut BTreeMap<String, String>,
) -> Result<Result<(), Refusal>, Error> {
    for option in options.sequence_values::<mlua::Table>() {
        let option = option?;
        let key: String = option.get(1)?;
        let path = format!("{prefix}{key}");
        if prefix.is_empty() && key == super::field::VERSION {
            continue;
        }
        let value: mlua::Value = user.get(key.as_str())?;
        let inner = write::inner(&option)?;
        let text = match (inner, value) {
            (_, mlua::Value::Nil) => continue,
            (Some(inner), mlua::Value::Table(value)) if write::nested(&value) => {
                let inner = values(literal, &inner, &value, &format!("{path}."), set)?;
                if inner.is_err() {
                    return Ok(inner);
                }
                continue;
            }
            (_, value) => match literal.call::<Option<String>>(value)? {
                Some(text) => text,
                None => return Ok(Err(Refusal::Value { path })),
            },
        };
        set.insert(path, text);
    }
    Ok(Ok(()))
}

/// Whether `text`, written from `source`, loads as `source` does and is
/// current, or why not.
pub(crate) fn verified(
    source: &str,
    text: &str,
    name: &str,
    home: Option<&Path>,
) -> Result<Result<(), Refusal>, Error> {
    let lua = lua(home)?;
    let old = match run(&lua, source, name) {
        Ok(old) => old,
        Err(error) => return Ok(Err(invalid(error))),
    };
    let new = match run(&lua, text, name) {
        Ok(new) => new,
        Err(error) => return Ok(Err(Refusal::Broken(error))),
    };
    let literal = write::literal(&lua)?;
    if !same(&literal, &old, &new) {
        return Ok(Err(Refusal::Mismatch));
    }
    let before = match resolve(Some((source, name)), home) {
        Ok(before) => before,
        Err(error) => return Ok(Err(invalid(error))),
    };
    let after =
        match resolve(Some((text, name)), home).and_then(|after| Ok((after, since(&new, name)?))) {
            Ok(after) => after,
            Err(error) => return Ok(Err(Refusal::Broken(error))),
        };
    let (after, since) = after;
    let current = lacking(text, name, home).is_ok_and(|lacking| lacking.is_none())
        && older(&lua, since.as_ref()).is_ok_and(|older| !older);
    Ok(
        match (unversioned(&after) == unversioned(&before), current) {
            (false, _) => Err(Refusal::Mismatch),
            (true, false) => Err(Refusal::Incomplete),
            (true, true) => Ok(()),
        },
    )
}

/// Whether `old` and `new` set the same values, `version` aside: a group
/// of options set to an empty table sets nothing.
fn same(literal: &mlua::Function, old: &mlua::Table, new: &mlua::Table) -> bool {
    let (Some(old), Some(new)) = (leaves(literal, old, ""), leaves(literal, new, "")) else {
        return false;
    };
    old == new
}

/// Each value `table` sets, as Lua source by path, but its
/// `version`; `None` when one cannot be written.
fn leaves(
    literal: &mlua::Function,
    table: &mlua::Table,
    prefix: &str,
) -> Option<BTreeMap<String, String>> {
    let mut out = BTreeMap::new();
    for pair in table.pairs::<mlua::Value, mlua::Value>() {
        let (key, value) = pair.ok()?;
        let key = key.to_string().ok()?;
        let path = format!("{prefix}{key}");
        if path == super::field::VERSION {
            continue;
        }
        let text = match value {
            mlua::Value::Table(inner) if write::nested(&inner) => {
                out.extend(leaves(literal, &inner, &format!("{path}."))?);
                continue;
            }
            value => literal.call::<Option<String>>(value).ok()??,
        };
        out.insert(path, text);
    }
    Some(out)
}
