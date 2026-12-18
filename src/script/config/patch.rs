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
    let template = template()?;
    let patched = match added(source, &template, &lacking.options) {
        Ok(patched) => patched,
        Err(reason) => return Ok(Patched::Unsafe(reason)),
    };
    // a file that would load differently is left as the user wrote it
    let user = run(&lua, source, name)?;
    let same = resolve(Some((&patched, name)))
        .ok()
        .zip(overlaid(&lua, &user).ok())
        .is_some_and(|(patched, before)| patched == before);
    let named = matches!(lacking_after(&patched, name), Ok(true));
    Ok(match same && named {
        true => Patched::Updated(patched),
        false => Patched::Unsafe("added to, it would not load the same".to_string()),
    })
}

/// Whether `patched` is current: it names every option and this version.
fn lacking_after(patched: &str, name: &str) -> Result<bool, Error> {
    let lua = lua()?;
    let since = since(&run(&lua, patched, name)?, name)?;
    Ok(lacking(patched, name)?.is_none() && !older(&lua, since.as_ref())?)
}

/// One run of template lines and how deep each sits under its first.
struct Lines(Vec<(usize, String)>);

/// `source` with each of `missing` added from `template`, and its version
/// set to the template's, or why that cannot be done safely.
fn added(source: &str, template: &str, missing: &[String]) -> Result<String, String> {
    let user = scan::scan(source);
    let Some(root) = user.tables.first() else {
        return Err("it returns no table to add to".to_string());
    };
    // the template's options are comments; set, its layout can be read,
    // line for line the same
    let set = uncommented(template);
    let shown = scan::scan(&set);
    let template_lines: Vec<&str> = template.lines().collect();
    let unit = indent_unit(source);
    let missing: BTreeSet<Vec<&str>> = missing
        .iter()
        .map(|path| path.split('.').collect())
        .collect();
    // what goes into each of the user's tables, by its index, in the
    // template's order
    let mut into: BTreeMap<usize, (Vec<Lines>, bool)> = BTreeMap::new();
    let mut groups_added: BTreeSet<Vec<String>> = BTreeSet::new();
    for key in &shown.keys {
        let path: Vec<&str> = key.path.iter().map(String::as_str).collect();
        if !missing.contains(&path) {
            continue;
        }
        let parent = &key.path[..key.path.len() - 1];
        let (depth, table) = (0..=parent.len())
            .rev()
            .find_map(|depth| {
                let index = user
                    .tables
                    .iter()
                    .position(|table| table.path == parent[..depth])?;
                Some((depth, index))
            })
            .ok_or("its tables could not be found")?;
        let entry = into.entry(table).or_default();
        if depth == parent.len() {
            let line = template_lines[key.line].trim_start().to_string();
            entry.0.push(Lines(vec![(0, line)]));
            continue;
        }
        let group = parent[..=depth].to_vec();
        if !groups_added.insert(group.clone()) {
            continue;
        }
        let block = shown
            .tables
            .iter()
            .find(|table| table.path == group)
            .ok_or("a group is missing from the template")?;
        let first = set[..block.open].matches('\n').count();
        let end = set[..block.close].matches('\n').count();
        let base = tabs(template_lines[first]);
        let lines = template_lines[first..=end]
            .iter()
            .map(|line| (tabs(line) - base, line.trim_start().to_string()))
            .collect();
        entry.0.push(Lines(lines));
        entry.1 = true;
    }
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    for (index, (runs, code)) in into {
        let table = &user.tables[index];
        let depth = table.path.len() + 1;
        let mut text = String::new();
        for (deeper, line) in runs.iter().flat_map(|run| &run.0) {
            text.push_str(&unit.repeat(depth + deeper));
            text.push_str(line);
            text.push('\n');
        }
        let line_start = source[..table.close].rfind('\n').map_or(0, |n| n + 1);
        if source[line_start..table.close].trim().is_empty() {
            edits.push((line_start, line_start, text));
        } else {
            let closing = unit.repeat(depth - 1);
            edits.push((table.close, table.close, format!("\n{text}{closing}")));
        }
        let before = source[..table.last].trim_end().chars().next_back();
        if code && !matches!(before, Some(',' | ';' | '{')) {
            edits.push((table.last, table.last, ",".to_string()));
        }
    }
    let version = shown
        .keys
        .iter()
        .find(|key| key.path == ["version"])
        .and_then(|key| key.string.clone())
        .map(|span| set[span].to_string())
        .ok_or("the template names no version")?;
    match user.keys.iter().find(|key| key.path == ["version"]) {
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
            edits.push((at, at, format!("\n{unit}{}\n", line.trim_start())));
        }
    }
    edits.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    let mut patched = source.to_string();
    for (start, end, text) in edits {
        patched.replace_range(start..end, &text);
    }
    Ok(patched)
}

/// The indent the file uses, else a tab as the template does.
fn indent_unit(source: &str) -> String {
    source
        .lines()
        .map(|line| &line[..line.len() - line.trim_start().len()])
        .find(|indent| !indent.is_empty())
        .map_or("\t".to_string(), |indent| match indent.starts_with('\t') {
            true => "\t".to_string(),
            false => indent.to_string(),
        })
}

fn tabs(line: &str) -> usize {
    line.len() - line.trim_start_matches('\t').len()
}
