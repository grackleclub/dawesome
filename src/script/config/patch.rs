//! settings.lua brought up to date in place: each missing option added as
//! the template writes it, and the version set, with every other byte of
//! the user's file kept.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    lacking, lacking::uncommented, lua, older, overlaid, resolve, run, since, template, write,
    Error,
};

mod scan;

/// What became of a user's settings.
#[derive(Debug)]
pub(crate) enum Patched {
    /// it names every option this version has
    Current,
    /// the file with the missing options added
    Updated(String),
    /// it sets these keys this version has no option for, by path
    Dropped(Vec<String>),
    /// it cannot be added to safely, for this reason
    Unsafe(String),
}

/// `source`, named `name`, with the options it lacks added.
pub(crate) fn patch(source: &str, name: &str) -> Result<Patched, Error> {
    let lua = lua()?;
    let user = run(&lua, source, name)?;
    since(&user, name)?;
    let mut dropped = Vec::new();
    write::prune(&write::options(&lua)?, &user, "", &mut dropped)?;
    if !dropped.is_empty() {
        dropped.sort();
        return Ok(Patched::Dropped(dropped));
    }
    let Some(lacking) = lacking(source, name)? else {
        return Ok(Patched::Current);
    };
    // pruning emptied what it dropped; a fresh run is the file as written
    let user = run(&lua, source, name)?;
    let before = match overlaid(&lua, &user) {
        Ok(before) => before,
        Err(error) => {
            return Ok(Patched::Unsafe(format!(
                "it does not load as written: {error:#}"
            )))
        }
    };
    let template = template()?;
    let patched = match added(&lua, source, &template, &lacking.options, &user) {
        Ok(patched) => patched,
        Err(reason) => return Ok(Patched::Unsafe(reason)),
    };
    let after = match resolve(Some((&patched, name))) {
        Ok(after) => after,
        Err(error) => {
            return Ok(Patched::Unsafe(format!(
                "added to, it would not load: {error:#}"
            )))
        }
    };
    Ok(match after == before && current(&patched, name)? {
        true => Patched::Updated(patched),
        false => Patched::Unsafe("added to, it would not load the same".to_string()),
    })
}

/// The line, from 1, that sets `key`, a path such as `tui.poll`, in the
/// table `source` returns.
pub(crate) fn key_line(source: &str, key: &str) -> Option<u32> {
    let want: Vec<&str> = key.split('.').collect();
    let layout = scan::scan(source).ok()?;
    let found = layout.keys.iter().find(|found| found.path == want)?;
    u32::try_from(found.line + 1).ok()
}

/// Whether `patched` names every option and this version.
fn current(patched: &str, name: &str) -> Result<bool, Error> {
    let lua = lua()?;
    let since = since(&run(&lua, patched, name)?, name)?;
    Ok(lacking(patched, name)?.is_none() && !older(&lua, since.as_ref())?)
}

/// Whether `table` sets anything at `path`.
fn set_at(table: &mlua::Table, path: &[String]) -> bool {
    let Some((first, rest)) = path.split_first() else {
        return true;
    };
    match table.raw_get::<mlua::Value>(first.as_str()) {
        Ok(mlua::Value::Nil) | Err(_) => false,
        Ok(mlua::Value::Table(inner)) => set_at(&inner, rest),
        Ok(_) => true,
    }
}

/// `source` with each of `missing` added from `template`, and its version
/// set to the template's, or why that cannot be done safely. `user` is the
/// table it loads as.
fn added(
    lua: &mlua::Lua,
    source: &str,
    template: &str,
    missing: &[String],
    user: &mlua::Table,
) -> Result<String, String> {
    let layout = scan::scan(source)?;
    if layout.bracketed {
        return Err("it sets a key as [\"key\"] =; add the newer options by hand".to_string());
    }
    let Some(root) = layout.tables.first() else {
        return Err("it returns no table literal to add to".to_string());
    };
    // the template's options are comments; set, its layout can be read,
    // line for line the same
    let set = uncommented(lua, template);
    let shown = scan::scan(&set)?;
    let template_lines: Vec<&str> = template.lines().collect();
    let newline = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let unit = indent_unit(source, &layout);
    let missing: BTreeSet<Vec<&str>> = missing
        .iter()
        .map(|path| path.split('.').collect())
        .collect();
    // each template line going into one of the user's tables, and how much
    // deeper than that table's own options it sits
    let mut into: BTreeMap<usize, Vec<(usize, String)>> = BTreeMap::new();
    let mut groups: BTreeSet<Vec<String>> = BTreeSet::new();
    for key in &shown.keys {
        let path: Vec<&str> = key.path.iter().map(String::as_str).collect();
        if !missing.contains(&path) {
            continue;
        }
        let parent = &key.path[..key.path.len() - 1];
        let (depth, table) = (0..=parent.len())
            .rev()
            .find_map(|depth| {
                let index = layout
                    .tables
                    .iter()
                    .position(|table| table.path == parent[..depth])?;
                Some((depth, index))
            })
            .ok_or("its tables could not be found")?;
        let entry = into.entry(table).or_default();
        if depth == parent.len() {
            let line = template_lines
                .get(key.line)
                .ok_or("the template is out of step")?;
            entry.push((0, line.trim_start().to_string()));
            continue;
        }
        let group = parent[..=depth].to_vec();
        if !groups.insert(group.clone()) {
            continue;
        }
        // a value the file builds some other way would be shadowed
        if set_at(user, &group) {
            return Err(format!(
                "`{}` is set some way this cannot follow; add its newer options by hand",
                group.join(".")
            ));
        }
        let block = shown
            .tables
            .iter()
            .find(|table| table.path == group)
            .ok_or("a group is missing from the template")?;
        let first = set[..block.open].matches('\n').count();
        let end = set[..block.close].matches('\n').count();
        let lines = template_lines
            .get(first..=end)
            .ok_or("the template is out of step")?;
        let base = tabs(lines[0]);
        entry.extend(lines.iter().map(|line| {
            (
                tabs(line).saturating_sub(base),
                line.trim_start().to_string(),
            )
        }));
    }
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    for (index, adding) in into {
        let table = &layout.tables[index];
        let depth = table.path.len() + 1;
        let lines: Vec<String> = adding
            .iter()
            .map(|(deeper, line)| format!("{}{line}", unit.repeat(depth + deeper)))
            .collect();
        let line_start = source[..table.close].rfind('\n').map_or(0, |n| n + 1);
        if source[line_start..table.close].trim().is_empty() {
            let text: String = lines
                .iter()
                .map(|line| format!("{line}{newline}"))
                .collect();
            edits.push((line_start, line_start, text));
        } else {
            // a one-line table opens at its closing brace, its trailing
            // space dropped
            let end = source[..table.close].trim_end().len().max(table.last);
            let text: String = lines
                .iter()
                .map(|line| format!("{newline}{line}"))
                .collect();
            let closing = unit.repeat(depth - 1);
            edits.push((end, table.close, format!("{text}{newline}{closing}")));
        }
        // a separator always, so an inserted line can be uncommented
        let before = source[..table.last].trim_end().chars().next_back();
        if !matches!(before, Some(',' | ';' | '{')) {
            edits.push((table.last, table.last, ",".to_string()));
        }
    }
    let version = shown
        .keys
        .iter()
        .find(|key| key.path == ["version"])
        .and_then(|key| key.string.clone())
        .and_then(|span| set.get(span))
        .ok_or("the template names no version")?
        .to_string();
    match layout.keys.iter().find(|key| key.path == ["version"]) {
        Some(key) => {
            let span = key
                .string
                .clone()
                .ok_or("its version is not a plain string")?;
            edits.push((span.start, span.end, version));
        }
        None => {
            let line = template_lines
                .iter()
                .find(|line| line.trim_start().starts_with("version ="))
                .ok_or("the template names no version")?;
            let at = root.open + 1;
            let rest = source[at..].split('\n').next().unwrap_or_default();
            let text = match rest.trim().is_empty() {
                true => format!("{newline}{unit}{}", line.trim_start()),
                false => format!("{newline}{unit}{}{newline}{unit}", line.trim_start()),
            };
            edits.push((at, at, text));
        }
    }
    edits.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    let mut patched = source.to_string();
    for (start, end, text) in edits {
        if !patched.is_char_boundary(start) || !patched.is_char_boundary(end) {
            return Err("an edit would split a character".to_string());
        }
        patched.replace_range(start..end, &text);
    }
    Ok(patched)
}

/// The indent of the returned table's first option, else a tab as the
/// template uses.
fn indent_unit(source: &str, layout: &scan::Layout) -> String {
    let first = layout.keys.iter().find(|key| key.path.len() == 1);
    let line = first.and_then(|key| source.lines().nth(key.line));
    let indent = line.map_or("", |line| &line[..line.len() - line.trim_start().len()]);
    match indent {
        "" => "\t".to_string(),
        indent if indent.starts_with('\t') => "\t".to_string(),
        indent => indent.to_string(),
    }
}

fn tabs(line: &str) -> usize {
    line.len() - line.trim_start_matches('\t').len()
}
