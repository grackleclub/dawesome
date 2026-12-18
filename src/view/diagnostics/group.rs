use std::mem::discriminant;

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
    let mut help: Vec<String> = Vec::new();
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

/// The kind of value every member of `group` is about, else of the one
/// that made them all, when they share one.
pub fn noun(group: &Group) -> Option<&'static str> {
    let shared = |of: fn(&Diagnostic) -> Option<&'static str>| {
        let first = of(group.members[0])?;
        group
            .members
            .iter()
            .all(|d| of(d) == Some(first))
            .then_some(first)
    };
    shared(|d| d.noun).or_else(|| shared(|d| d.owner))
}
