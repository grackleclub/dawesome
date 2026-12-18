//! Each group drawn by miette, with what it lists and what to do beneath.

use std::fmt::Write as _;
use std::io::IsTerminal;

use crossterm::style::Stylize;

use super::group::{fold_help, groups, noun, Group};
use crate::diagnostic::{Diagnostic, Related, Role};
use crate::spec::Severity;

mod shown;
mod source;

use shown::Shown;

/// Every group in order, then a count when there is more than one
/// diagnostic.
pub fn draw(diagnostics: &[Diagnostic], color: bool) -> String {
    draw_in(diagnostics, color, 1)
}

/// As [`draw`], for diagnostics from `files` files, which the count names
/// when more than one.
pub fn draw_in(diagnostics: &[Diagnostic], color: bool, files: usize) -> String {
    let mut out: String = groups(diagnostics)
        .iter()
        .map(|group| drawn(group, color))
        .collect();
    if let Some((errors, warnings)) = closing(diagnostics, files) {
        let parts: Vec<String> = [(errors, "error"), (warnings, "warning")]
            .into_iter()
            .filter(|(n, _)| *n > 0)
            .map(|(n, noun)| plural(n, noun))
            .collect();
        match (parts.is_empty(), files) {
            (true, _) => {}
            (false, 1) => {
                let _ = writeln!(out, "\n{}", parts.join(", "));
            }
            (false, files) => {
                let _ = writeln!(out, "\n{} in {}", parts.join(", "), plural(files, "file"));
            }
        }
    }
    out
}

/// The errors and warnings the closing line counts, when there is one:
/// for more than one diagnostic, or diagnostics from more than one file.
fn closing(diagnostics: &[Diagnostic], files: usize) -> Option<(usize, usize)> {
    (diagnostics.len() > 1 || files > 1).then(|| count(diagnostics))
}

/// How many errors, and how many warnings.
pub fn count(diagnostics: &[Diagnostic]) -> (usize, usize) {
    let of = |severity| {
        diagnostics
            .iter()
            .filter(|d| d.severity == severity)
            .count()
    };
    (of(Severity::Error), of(Severity::Warn))
}

/// Escape codes only for a terminal, and never under `NO_COLOR`.
pub fn color() -> bool {
    std::io::stderr().is_terminal()
        && std::env::var_os(crate::env::NO_COLOR).is_none_or(|v| v.is_empty())
}

fn plural(n: usize, noun: &str) -> String {
    match n {
        1 => format!("1 {noun}"),
        n => format!("{n} {noun}s"),
    }
}

/// What a group of more than one says it holds.
fn tally(members: &[&Diagnostic]) -> String {
    let errors = members
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .count();
    let warnings = members.len() - errors;
    match (errors, warnings) {
        (0, n) => plural(n, "warning"),
        (n, 0) => plural(n, "error"),
        (e, w) => format!("{} and {}", plural(e, "error"), plural(w, "warning")),
    }
}

fn drawn(group: &Group, color: bool) -> String {
    let members = &group.members;
    let first = members[0];
    // a member is named by what it is about when members differ in that
    let named = members.iter().any(|d| d.about != first.about);
    let text = |d: &Diagnostic| {
        let about = d.about.as_deref().filter(|_| named);
        about
            .into_iter()
            .chain([d.message.as_str()])
            .chain(d.causes.iter().map(String::as_str))
            .collect::<Vec<_>>()
            .join(": ")
    };
    // an item of one diagnostic takes `None`, a member its own level
    let leveled = |d: &&Diagnostic| (Some(d.severity), text(d));
    let (message, mut marks, items, causes): (_, _, Vec<(Option<Severity>, String)>, _) =
        match (members.len(), group.place) {
            (1, _) => (
                first.message.clone(),
                first.related.clone(),
                first
                    .items
                    .iter()
                    .map(|item| (None, item.clone()))
                    .collect(),
                first.causes.clone(),
            ),
            (_, Some(place)) => {
                let noun = noun(group);
                let head = format!("{} on this {}", tally(members), noun.unwrap_or("line"));
                let shared = members
                    .iter()
                    .all(|d| d.place.as_ref().map(|p| &p.field) == Some(&place.field));
                if shared {
                    let label = match noun {
                        Some(noun) => format!("this {noun}"),
                        None => place.field.clone().unwrap_or_else(|| "here".to_string()),
                    };
                    let items = members.iter().map(leveled).collect();
                    (head, vec![here(place, label)], items, Vec::new())
                } else {
                    let marks = members
                        .iter()
                        .filter_map(|d| Some(here(d.place.as_ref()?, text(d))))
                        .collect();
                    (head, marks, Vec::new(), Vec::new())
                }
            }
            (_, None) => {
                let items: Vec<String> = members.iter().flat_map(|d| d.items.clone()).collect();
                match items.len() == members.len() {
                    true => (
                        first.message.clone(),
                        Vec::new(),
                        items.into_iter().map(|item| (None, item)).collect(),
                        Vec::new(),
                    ),
                    false => (
                        tally(members),
                        Vec::new(),
                        members.iter().map(leveled).collect(),
                        Vec::new(),
                    ),
                }
            }
        };
    if marks.is_empty() {
        if let Some(place) = group.place {
            marks.push(here(place, "here".to_string()));
        }
    }
    // the other places each member names, as an instrument's own line
    if members.len() > 1 {
        let at = |r: &Related| {
            group
                .place
                .is_some_and(|p| p.file == r.place.file && p.line == r.place.line)
        };
        for related in members.iter().flat_map(|d| &d.related) {
            if !at(related) && !marks.contains(related) {
                marks.push(related.clone());
            }
        }
    }
    let severity = match group.severity {
        Severity::Debug | Severity::Info => miette::Severity::Advice,
        Severity::Warn => miette::Severity::Warning,
        Severity::Error => miette::Severity::Error,
    };
    let about = match members.len() {
        1 => first.about.as_deref(),
        _ => None,
    };
    let shown = Shown::new(message, severity, &marks, group.place, causes, about);
    let mut out = shown.render(color);
    for (level, item) in items {
        let _ = writeln!(out, "   {} {item}", glyph(level, color));
    }
    for help in fold_help(group) {
        let label = match color {
            true => "help:".cyan().to_string(),
            false => "help:".to_string(),
        };
        let _ = writeln!(out, "  {label} {help}");
    }
    out
}

/// The mark miette's theme gives `level`, coloured as it colours one, or
/// a plain bullet for an item of one diagnostic.
fn glyph(level: Option<Severity>, color: bool) -> String {
    let (mark, paint): (&str, fn(&str) -> String) = match level {
        None => return "·".to_string(),
        Some(Severity::Error) => ("×", |mark| mark.red().to_string()),
        Some(Severity::Warn) => ("⚠", |mark| mark.yellow().to_string()),
        Some(Severity::Debug | Severity::Info) => ("ℹ", |mark| mark.cyan().to_string()),
    };
    match color {
        true => paint(mark),
        false => mark.to_string(),
    }
}

fn here(place: &crate::diagnostic::Place, label: String) -> Related {
    Related {
        place: place.clone(),
        label,
        role: Role::Made(None),
    }
}
#[cfg(test)]
mod tests;
