//! settings.lua brought up to date by writing it again from the values it
//! loads as: each option the user set live with their value, every other
//! one commented out at its default, as `synth edit settings` writes it.

use std::collections::BTreeMap;

use super::{lacking, lua, older, resolve, run, since, write, Error, ErrorKind};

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
    /// a function it sets, by path, whose source cannot be found
    #[error("the function {path} is set to cannot be copied")]
    Function { path: String },
    /// a value it sets, by path, has no Lua literal
    #[error("{path} is set to a value that cannot be written")]
    Value { path: String },
    /// written again, it would not load, as when a function it sets
    /// reads its file's locals
    #[error("written again, it would not load")]
    Broken(#[source] Error),
    /// written again, it would load other values
    #[error("written again, it would not load the same")]
    Mismatch,
}

/// `source`, named `name`, written again when it lacks an option.
pub(crate) fn rewrite(source: &str, name: &str) -> Result<Rewritten, Error> {
    let lua = lua()?;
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
    let Some(lacking) = lacking(source, name)? else {
        return Ok(Rewritten::Current);
    };
    if let Err(error) = resolve(Some((source, name))) {
        return Ok(Rewritten::Refused(invalid(error)));
    }
    let literal = write::literal(&lua)?;
    let mut set = BTreeMap::new();
    let options = write::options(&lua)?;
    if let Err(refusal) = values(&literal, &options, &user, source, "", &mut set)? {
        return Ok(Rewritten::Refused(refusal));
    }
    let text = write::write(&lua, &set)?;
    Ok(match verified(source, &text, name)? {
        Ok(()) => Rewritten::Updated {
            text,
            added: lacking.options,
        },
        Err(refusal) => Rewritten::Refused(refusal),
    })
}

/// [`Refusal::Invalid`], for `error`: for an outdated file, its own
/// fault, not the advice to sync that this refusal would contradict.
fn invalid(error: Error) -> Refusal {
    Refusal::Invalid(match error.kind() {
        ErrorKind::ConfigOutdated { source, .. } => (**source).clone(),
        _ => error,
    })
}

/// Adds to `set`, by path, each option `user` sets, as Lua source: a
/// function as its lines in `source`, anything else as a literal.
fn values(
    literal: &mlua::Function,
    options: &mlua::Table,
    user: &mlua::Table,
    source: &str,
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
                let inner = values(literal, &inner, &value, source, &format!("{path}."), set)?;
                if inner.is_err() {
                    return Ok(inner);
                }
                continue;
            }
            (_, mlua::Value::Function(function)) => {
                match function_source(source, &function, &key) {
                    Some(text) => text,
                    None => return Ok(Err(Refusal::Function { path })),
                }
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

/// The source of `function`, set to `key`: a function expression cut from
/// the lines of `source` that define it, after `key =` when it is there.
fn function_source(source: &str, function: &mlua::Function, key: &str) -> Option<String> {
    let info = function.info();
    if info.what != "Lua" {
        return None;
    }
    let (first, last) = (info.line_defined?, info.last_line_defined?);
    let lines: Vec<&str> = source.lines().collect();
    let text = lines.get(first.checked_sub(1)?..last)?.join("\n");
    let head = lines[first - 1].len();
    let tail = text.len() - lines[last - 1].len();
    let from = assigned(lines[first - 1], key).unwrap_or(0);
    let starts: Vec<usize> = words(&text, "function")
        .filter(|&at| from <= at && at < head)
        .collect();
    let ends: Vec<usize> = words(&text, "end")
        .map(|at| at + "end".len())
        .filter(|&at| at > tail)
        .collect();
    // the one span that is a single function on its own
    let lua = mlua::Lua::new();
    starts.iter().find_map(|&start| {
        ends.iter().rev().find_map(|&end| {
            let cut = text.get(start..end)?;
            let got = lua.load(format!("return {cut}")).eval::<mlua::MultiValue>();
            match got.ok()?.into_vec().as_slice() {
                [mlua::Value::Function(_)] => Some(cut.to_string()),
                _ => None,
            }
        })
    })
}

/// Where the value starts that `line`, before any comment, sets `name` to.
pub(crate) fn assigned(line: &str, name: &str) -> Option<usize> {
    let code = line.split("--").next().unwrap_or_default();
    words(code, name).find_map(|at| {
        let after = at + name.len();
        let rest = code[after..].trim_start();
        let eq = after + (code.len() - after - rest.len());
        (rest.starts_with('=') && !rest.starts_with("==")).then_some(eq + 1)
    })
}

/// Where `word` starts in `text` as a whole name.
fn words<'a>(text: &'a str, word: &'a str) -> impl Iterator<Item = usize> + 'a {
    let name = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    text.match_indices(word)
        .map(|(at, _)| at)
        .filter(move |&at| {
            !name(text[..at].chars().next_back()) && !name(text[at + word.len()..].chars().next())
        })
}

/// Whether `text`, written from `source`, loads as `source` does and is
/// current, or why not.
pub(crate) fn verified(source: &str, text: &str, name: &str) -> Result<Result<(), Refusal>, Error> {
    let lua = lua()?;
    let old = match run(&lua, source, name) {
        Ok(old) => old,
        Err(error) => return Ok(Err(invalid(error))),
    };
    let new = match run(&lua, text, name) {
        Ok(new) => new,
        Err(error) => return Ok(Err(Refusal::Broken(error))),
    };
    let literal = write::literal(&lua)?;
    if !same(&literal, &old, &new, source, text) {
        return Ok(Err(Refusal::Mismatch));
    }
    let before = match resolve(Some((source, name))) {
        Ok(before) => before,
        Err(error) => return Ok(Err(invalid(error))),
    };
    let after = match resolve(Some((text, name))).and_then(|after| Ok((after, since(&new, name)?)))
    {
        Ok(after) => after,
        Err(error) => return Ok(Err(Refusal::Broken(error))),
    };
    let (after, since) = after;
    let current = lacking(text, name).is_ok_and(|lacking| lacking.is_none())
        && older(&lua, since.as_ref()).is_ok_and(|older| !older);
    Ok(match after == before && current {
        true => Ok(()),
        false => Err(Refusal::Mismatch),
    })
}

/// Whether `old`, from `source`, and `new`, from `text`, set the same
/// values, `version` aside: a group of options set to an empty table sets
/// nothing.
fn same(
    literal: &mlua::Function,
    old: &mlua::Table,
    new: &mlua::Table,
    source: &str,
    text: &str,
) -> bool {
    let (Some(old), Some(new)) = (
        leaves(literal, old, source, ""),
        leaves(literal, new, text, ""),
    ) else {
        return false;
    };
    old == new
}

/// Each value `table`, from `source`, sets, as Lua source by path, but its
/// `version`; `None` when one cannot be written.
fn leaves(
    literal: &mlua::Function,
    table: &mlua::Table,
    source: &str,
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
                out.extend(leaves(literal, &inner, source, &format!("{path}."))?);
                continue;
            }
            mlua::Value::Function(function) => function_source(source, &function, &key)?,
            value => literal.call::<Option<String>>(value).ok()??,
        };
        out.insert(path, text);
    }
    Some(out)
}
