//! The shape of a scene as its constructors built it.
//!
//! Every constructor stamps the table it returns with its kind and the line
//! that called it, on the table's metatable so `pairs()` never sees them.
//! The walk reads those stamps from the root down: it checks that each field
//! holds the kind it should, rejects cycles, and records every stamped table
//! by the first path it is found at.

use super::error::{path_text, PathSegment};
use super::{field, Error, ErrorKind};
use crate::spec::Node;

/// What a constructor wrote on a table's metatable.
struct Stamp {
    kind: String,
    at: String,
}

fn stamp(table: &mlua::Table) -> mlua::Result<Option<Stamp>> {
    let Some(meta) = table.metatable() else {
        return Ok(None);
    };
    let kind: Option<String> = meta.get(field::STAMP_KIND)?;
    let at: Option<String> = meta.get(field::STAMP_AT)?;
    Ok(kind.map(|kind| Stamp {
        kind,
        at: at.unwrap_or_default(),
    }))
}

/// The kind a constructor stamped on `table`, if one did.
pub(super) fn kind(table: &mlua::Table) -> mlua::Result<Option<String>> {
    Ok(stamp(table)?.map(|found| found.kind))
}

/// The kinds an `input` may be: every input played by hand.
const INPUTS: [&str; 2] = ["keyboard", "midi"];

/// The kinds an `effects` entry may be.
const EFFECTS: [&str; 2] = ["filter", "dsp"];

/// Where a constructor said it made `table`, if one stamped it.
pub(super) fn made_at(table: &mlua::Table) -> mlua::Result<Option<String>> {
    Ok(stamp(table)?.map(|found| found.at))
}

/// The instruments `input:connect` routed this table's notes to, in order.
/// Kept on the metatable, so `pairs` never sees it.
pub(super) fn connected(table: &mlua::Table) -> Result<Vec<mlua::Table>, Error> {
    let Some(meta) = table.metatable() else {
        return Ok(Vec::new());
    };
    let Some(list) = meta.get::<Option<mlua::Table>>(field::STAMP_CONNECTED)? else {
        return Ok(Vec::new());
    };
    let mut targets = Vec::new();
    for (i, value) in list.sequence_values::<mlua::Value>().enumerate() {
        match value? {
            mlua::Value::Table(target) => targets.push(target),
            other => {
                return Err(Error::from(ErrorKind::NotATable {
                    expected: "instrument",
                    got: other.type_name(),
                })
                .within(PathSegment::Index(i + 1))
                .within(PathSegment::Field(field::STAMP_CONNECTED.to_string())))
            }
        }
    }
    Ok(targets)
}

/// The options the scene set on a keyboard, as `keyboard` stamps them;
/// none for a table it did not stamp.
pub(super) fn set(table: &mlua::Table) -> mlua::Result<std::collections::HashSet<String>> {
    let Some(meta) = table.metatable() else {
        return Ok(Default::default());
    };
    let Some(set) = meta.get::<Option<mlua::Table>>(field::STAMP_SET)? else {
        return Ok(Default::default());
    };
    set.pairs::<String, bool>()
        .filter_map(|pair| pair.map(|(key, set)| set.then_some(key)).transpose())
        .collect()
}

/// What a field must hold, decided by the kind of the table holding it.
enum Expect {
    One(&'static str),
    /// a list of values, each of this kind
    ListOf(&'static str),
}

fn expected(parent: &str, key: &str) -> Option<Expect> {
    Some(match (parent, key) {
        ("instrument", "envelope") => Expect::One("envelope"),
        ("instrument", "oscillator") => Expect::One("osc"),
        ("osc", "position_mod") => Expect::One("lfo"),
        ("filter", "cutoff_mod") => Expect::One("lfo"),
        ("scene", "play") => Expect::ListOf("sequence"),
        ("scene", "input") => Expect::ListOf("input"),
        ("midi", "device") => Expect::One("device"),
        ("scene", "effects") => Expect::ListOf("effect"),
        ("scene", "tuning") => Expect::One("tuning"),
        ("tuning", "temperament") => Expect::One("temperament"),
        ("note", "instrument") => Expect::One("instrument"),
        ("scene", "key") => Expect::One("key"),
        ("key", "scale") => Expect::One("scale"),
        ("scale", "system") => Expect::One("system"),
        ("scale", "parent") => Expect::One("scale"),
        _ => return None,
    })
}

/// `error` at `path`, such as `play[1].steps[1][1].instrument.envelope`.
fn at(error: ErrorKind, path: &[(PathSegment, Option<String>)]) -> Error {
    let mut error = Error::from(error);
    for (segment, made) in path.iter().rev() {
        error = error.within_made(segment.clone(), made.as_deref());
    }
    error
}

/// Each segment from the root, with where its table was made when a
/// constructor stamped it.
type Trail = Vec<(PathSegment, Option<String>)>;

fn segments(path: &Trail) -> Vec<PathSegment> {
    path.iter().map(|(segment, _)| segment.clone()).collect()
}

fn check(table: &mlua::Table, kind: &'static str, path: &Trail) -> Result<(), Error> {
    match stamp(table)? {
        Some(found) if found.kind == kind => Ok(()),
        Some(found) if kind == "input" && INPUTS.contains(&found.kind.as_str()) => Ok(()),
        Some(found) if kind == "effect" && EFFECTS.contains(&found.kind.as_str()) => Ok(()),
        Some(found) => {
            let mut path = path.clone();
            if let Some(last) = path.last_mut() {
                last.1 = Some(found.at.clone());
            }
            Err(at(
                ErrorKind::WrongKind {
                    expected: kind,
                    got: found.kind,
                    at: found.at,
                },
                &path,
            ))
        }
        None => Err(at(ErrorKind::PlainTable { expected: kind }, path)),
    }
}

/// Walks the scene from its root and returns every stamped table, sorted by
/// path. Fails on a root that is not a scene, on a field holding the wrong
/// kind, and on a cycle.
pub(super) fn walk(root: &mlua::Table, source: &str) -> Result<Vec<Node>, Error> {
    match stamp(root)? {
        Some(found) if found.kind == "scene" => {}
        Some(found) => {
            // a tail call, as below
            let at = match found.at.as_str() {
                super::BUILT_IN => source.to_string(),
                _ => found.at,
            };
            return Err(ErrorKind::RootKind {
                got: found.kind,
                at,
            }
            .into());
        }
        None => return Err(ErrorKind::RootPlainTable.into()),
    }
    let mut nodes = Vec::new();
    let mut seen = std::collections::HashSet::new();
    visit(root, Vec::new(), &mut Vec::new(), &mut seen, &mut nodes)?;
    // `return daw.scene({...})` is a tail call, which drops the file's
    // own frame before the constructor runs, so the root names its file
    if let Some(root) = nodes.iter_mut().find(|node| node.path.is_empty()) {
        if root.at == super::BUILT_IN {
            root.at = source.to_string();
        }
    }
    nodes.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(nodes)
}

fn visit(
    table: &mlua::Table,
    mut path: Trail,
    ancestors: &mut Vec<*const std::ffi::c_void>,
    seen: &mut std::collections::HashSet<*const std::ffi::c_void>,
    nodes: &mut Vec<Node>,
) -> Result<(), Error> {
    // only ancestors count: a table shared by two fields is fine, one that
    // contains itself is not
    let here = table.to_pointer();
    if ancestors.contains(&here) {
        return Err(at(ErrorKind::Cycle, &path));
    }
    // an instrument plays many notes, and is checked and recorded once
    if !seen.insert(here) {
        return Ok(());
    }

    let found = stamp(table)?;
    if let (Some(last), Some(found)) = (path.last_mut(), &found) {
        last.1 = Some(found.at.clone());
    }
    // a row per note would bury the values a reload matches
    if let Some(found) = found.as_ref().filter(|found| found.kind != "note") {
        nodes.push(Node {
            path: path_text(&segments(&path)),
            kind: found.kind.clone(),
            at: found.at.clone(),
        });
    }

    ancestors.push(here);
    for pair in table.pairs::<mlua::Value, mlua::Value>() {
        let (key, value) = pair?;
        let mlua::Value::Table(child) = value else {
            continue;
        };
        let segment = match &key {
            mlua::Value::String(key) => PathSegment::Field(key.to_str()?.to_string()),
            // a negative key is no list entry, and is named as Lua shows it
            mlua::Value::Integer(index) => match usize::try_from(*index) {
                Ok(index) => PathSegment::Index(index),
                Err(_) => PathSegment::Field(format!("[{index}]")),
            },
            _ => continue,
        };
        let mut child_path = path.clone();
        child_path.push((segment, None));

        if let (Some(parent), mlua::Value::String(key)) = (&found, &key) {
            match expected(&parent.kind, &key.to_str()?) {
                Some(Expect::One(kind)) => check(&child, kind, &child_path)?,
                Some(Expect::ListOf(kind)) => {
                    // nothing reads a name in a list, so it would vanish
                    for pair in child.pairs::<mlua::Value, mlua::Value>() {
                        let index = match pair?.0 {
                            mlua::Value::Integer(index) => index,
                            other => {
                                return Err(at(
                                    ErrorKind::NotAList {
                                        key: other.to_string()?,
                                    },
                                    &child_path,
                                ))
                            }
                        };
                        if index < 1 || index as usize > child.raw_len() {
                            return Err(at(
                                ErrorKind::NotAList {
                                    key: index.to_string(),
                                },
                                &child_path,
                            ));
                        }
                    }
                    for (i, value) in child.sequence_values::<mlua::Value>().enumerate() {
                        let mut entry_path = child_path.clone();
                        entry_path.push((PathSegment::Index(i + 1), None));
                        match value? {
                            mlua::Value::Table(entry) => check(&entry, kind, &entry_path)?,
                            other => {
                                return Err(at(
                                    ErrorKind::NotATable {
                                        expected: kind,
                                        got: other.type_name(),
                                    },
                                    &entry_path,
                                ))
                            }
                        }
                    }
                }
                None => {}
            }
        }

        visit(&child, child_path, ancestors, seen, nodes)?;
    }
    for (i, target) in connected(table)?.into_iter().enumerate() {
        let mut target_path = path.clone();
        target_path.push((PathSegment::Field(field::STAMP_CONNECTED.to_string()), None));
        target_path.push((PathSegment::Index(i + 1), None));
        check(&target, "instrument", &target_path)?;
        visit(&target, target_path, ancestors, seen, nodes)?;
    }
    ancestors.pop();
    Ok(())
}
