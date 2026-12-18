use std::path::PathBuf;

use miette::{LabeledSpan, NamedSource};

use super::super::group::column;
use crate::diagnostic::{Related, Role};

/// What `marks` say of `file`, shown as `name`, such as
/// `` `lead` is made in lead.lua `` or `called from lead.lua`.
pub(super) fn heading(file: &str, name: &str, marks: &[Related]) -> String {
    let here: Vec<&Role> = marks
        .iter()
        .filter(|mark| mark.place.file == file)
        .map(|mark| &mark.role)
        .collect();
    let made: Vec<&str> = here
        .iter()
        .filter_map(|role| match role {
            Role::Made(name) => name.as_deref(),
            _ => None,
        })
        .collect();
    let mut parts = Vec::new();
    match made.as_slice() {
        [] if here.iter().any(|role| matches!(role, Role::Made(None))) => {
            parts.push(format!("made in {name}"));
        }
        [] => {}
        [one] => parts.push(format!("{one} is made in {name}")),
        many => parts.push(format!("{} are made in {name}", many.join(", "))),
    }
    if here.iter().any(|role| matches!(role, Role::Failed)) {
        parts.push(format!("failed in {name}"));
    }
    if here.iter().any(|role| matches!(role, Role::Called)) {
        parts.push(format!("called from {name}"));
    }
    if here.iter().any(|role| matches!(role, Role::Logged)) {
        parts.push(format!("logged in {name}"));
    }
    parts.join("; ")
}

/// How each of `files` is shown: from the working folder when all are in
/// it, else from the deepest folder they share, so a scene in the custom
/// folder reads as `lick.lua`.
pub(super) fn relative(files: &[&str]) -> Vec<String> {
    let cwd = std::env::current_dir().ok();
    let full: Vec<PathBuf> = files
        .iter()
        .map(|file| match &cwd {
            Some(cwd) => cwd.join(file),
            None => PathBuf::from(file),
        })
        .collect();
    let base = match &cwd {
        Some(cwd) if full.iter().all(|path| path.starts_with(cwd)) => Some(cwd.clone()),
        _ => shared(&full),
    };
    files
        .iter()
        .zip(&full)
        .map(|(file, path)| {
            match base
                .as_deref()
                .and_then(|base| path.strip_prefix(base).ok())
            {
                Some(rest) if !rest.as_os_str().is_empty() => rest.display().to_string(),
                _ => (*file).to_string(),
            }
        })
        .collect()
}

/// The deepest folder holding every one of `paths`.
fn shared(paths: &[PathBuf]) -> Option<PathBuf> {
    let mut base = paths.first()?.parent()?.to_path_buf();
    while !paths.iter().all(|path| path.starts_with(&base)) {
        if !base.pop() {
            return None;
        }
    }
    Some(base)
}

/// `file`, shown as `name`, and a label on each of its lines `marks`
/// names, on the mark's value when the line shows it, when the file can be
/// read and holds at least one of them.
pub(super) fn snippet(
    file: &str,
    name: &str,
    marks: &[Related],
) -> Option<(NamedSource<String>, Vec<LabeledSpan>)> {
    let text = std::fs::read_to_string(file).ok()?;
    let labels: Vec<_> = marks
        .iter()
        .filter(|mark| mark.place.file == file)
        .filter_map(|mark| {
            let (start, len) = span(&text, mark.place.line?)?;
            let line = &text[start..start + len];
            let range = match mark.place.field.as_deref().and_then(|f| column(line, f)) {
                Some(range) => start + range.start..start + range.end,
                None => start..start + len,
            };
            Some(LabeledSpan::at(range, mark.label.clone()))
        })
        .collect();
    if labels.is_empty() {
        return None;
    }
    Some((NamedSource::new(name, text), labels))
}

/// Where line `line` (from 1) of `text` starts, and its length without its
/// line ending.
pub(super) fn span(text: &str, line: u32) -> Option<(usize, usize)> {
    let mut start = 0;
    for (n, content) in text.split_inclusive('\n').enumerate() {
        if n + 1 == line as usize {
            let len = content.trim_end_matches(['\n', '\r']).len();
            return Some((start, len));
        }
        start += content.len();
    }
    None
}
