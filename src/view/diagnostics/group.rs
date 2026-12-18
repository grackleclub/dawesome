use std::mem::discriminant;
use std::ops::Range;

use crate::diagnostic::{Diagnostic, Place, Source};
use crate::spec::Severity;

/// Diagnostics drawn as one: those at one line, or placeless ones of one
/// kind.
#[derive(Debug)]
pub struct Group<'a> {
    pub place: Option<&'a Place>,
    pub severity: Severity,
    pub members: Vec<&'a Diagnostic>,
}

/// Where `field = value` sits on `line`, matching `field` as a whole word.
pub fn column(line: &str, field: &str) -> Option<Range<usize>> {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    line.match_indices(field).find_map(|(start, _)| {
        let end = start + field.len();
        let before = line[..start].chars().next_back();
        let rest = &line[end..];
        if before.is_some_and(word) || rest.chars().next().is_some_and(word) {
            return None;
        }
        let after = rest.trim_start().strip_prefix('=')?;
        if after.starts_with('=') {
            return None;
        }
        let value = line.len() - after.len();
        Some(start..value + value_len(after))
    })
}

/// The length of the Lua value `text` starts with, up to the `,` or
/// closing bracket that ends it, without trailing space.
fn value_len(text: &str) -> usize {
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    let mut end = text.len();
    for (i, c) in text.char_indices() {
        if let Some(q) = quote {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                _ if c == q => quote = None,
                _ => {}
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' | '{' | '[' => depth += 1,
            ')' | '}' | ']' if depth == 0 => {
                end = i;
                break;
            }
            ')' | '}' | ']' => depth -= 1,
            ',' | ';' if depth == 0 => {
                end = i;
                break;
            }
            _ => {}
        }
    }
    text[..end].trim_end().len()
}

/// One group per line in first-seen order; placeless diagnostics of one
/// kind fold into one.
pub fn groups(diagnostics: &[Diagnostic]) -> Vec<Group<'_>> {
    let mut groups: Vec<Group<'_>> = Vec::new();
    for d in diagnostics {
        let found = groups.iter_mut().find(|g| match (g.place, &d.place) {
            (Some(a), Some(b)) => a.file == b.file && a.line == b.line,
            (None, None) => same_kind(&g.members[0].source, &d.source),
            _ => false,
        });
        match found {
            Some(group) => {
                group.severity = group.severity.max(d.severity);
                group.members.push(d);
            }
            None => groups.push(Group {
                place: d.place.as_ref(),
                severity: d.severity,
                members: vec![d],
            }),
        }
    }
    groups
}

fn same_kind(a: &Source, b: &Source) -> bool {
    match (a, b) {
        (Source::Script(a), Source::Script(b)) => discriminant(a) == discriminant(b),
        (Source::Scene(a), Source::Scene(b)) => discriminant(a) == discriminant(b),
        (Source::Cli(a), Source::Cli(b)) => discriminant(a) == discriminant(b),
        (Source::Fallback { .. }, Source::Fallback { .. }) => true,
        _ => false,
    }
}

/// What to do about a group: a fold offers the command for every member
/// first, then its first member's own; otherwise each member's, once.
pub fn fold_help(group: &Group) -> Vec<String> {
    let folded = group.place.is_none() && group.members.len() > 1;
    let mut help: Vec<String> = match group.members[0].source {
        Source::Fallback { .. } if folded => vec!["synth edit --restore".to_string()],
        _ => Vec::new(),
    };
    let members = match folded {
        true => &group.members[..1],
        false => &group.members[..],
    };
    for line in members.iter().flat_map(|d| &d.help) {
        if !help.contains(line) {
            help.push(line.clone());
        }
    }
    help
}
