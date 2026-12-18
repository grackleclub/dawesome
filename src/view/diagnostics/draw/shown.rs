use std::fmt;

use miette::{Diagnostic, GraphicalReportHandler, GraphicalTheme, LabeledSpan, NamedSource};

use super::source::{heading, relative, snippet};
use crate::diagnostic::{Place, Related};

/// A diagnostic with the lines it names attached, which the library leaves
/// out so it reads no file it was not asked to. Lines in a file other than
/// the primary one are drawn as related diagnostics, one per file.
pub(super) struct Shown {
    message: String,
    severity: miette::Severity,
    source: Option<NamedSource<String>>,
    labels: Vec<LabeledSpan>,
    related: Vec<Shown>,
    cause: Option<Cause>,
}

impl Shown {
    /// `marks` are labelled in order; `place`'s file goes under the message
    /// itself, else the first file named. Without a snippet of its own, the
    /// message leads with its place.
    pub(super) fn new(
        message: String,
        severity: miette::Severity,
        marks: &[Related],
        place: Option<&Place>,
        causes: Vec<String>,
        about: Option<&str>,
    ) -> Self {
        let mut files: Vec<&str> = Vec::new();
        for mark in marks {
            if !files.contains(&mark.place.file.as_str()) {
                files.push(&mark.place.file);
            }
        }
        if let Some(index) = place.and_then(|place| files.iter().position(|f| *f == place.file)) {
            let file = files.remove(index);
            files.insert(0, file);
        }
        let at = place.map(|place| {
            let file = crate::diagnostic::path_shown(std::path::Path::new(&place.file));
            match place.line {
                Some(line) => format!("{file}:{line}"),
                None => file,
            }
        });
        // what it is about leads only when the place does not already say it
        let raw = place.map(|place| match place.line {
            Some(line) => format!("{}:{line}", place.file),
            None => place.file.clone(),
        });
        let about =
            about.filter(|about| raw.as_deref() != Some(*about) && at.as_deref() != Some(*about));
        let placed = [at.as_deref(), about, Some(message.as_str())]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(": ");
        let mut shown = Self {
            message: placed,
            severity,
            source: None,
            labels: Vec::new(),
            related: Vec::new(),
            cause: Cause::chain(causes),
        };
        let names = relative(&files);
        for (n, (file, name)) in files.into_iter().zip(names).enumerate() {
            let Some((source, labels)) = snippet(file, &name, marks) else {
                continue;
            };
            if n == 0 {
                shown.source = Some(source);
                shown.labels = labels;
                // the snippet's header names the file and line
                shown.message.clone_from(&message);
            } else {
                shown.related.push(Self {
                    message: heading(file, &name, marks),
                    severity: miette::Severity::Advice,
                    source: Some(source),
                    labels,
                    related: Vec::new(),
                    cause: None,
                });
            }
        }
        shown
    }

    pub(super) fn render(&self, color: bool) -> String {
        let mut theme = match color {
            true => GraphicalTheme::unicode(),
            false => GraphicalTheme::unicode_nocolor(),
        };
        theme.characters.advice = "ℹ".into();
        let handler = GraphicalReportHandler::new_themed(theme).with_show_related_as_nested(true);
        let mut out = String::new();
        // only a fmt::Write into a String, which cannot fail
        let _ = handler.render_report(&mut out, self);
        out
    }
}

/// An underlying error's text, and the one beneath it.
#[derive(Debug)]
struct Cause {
    text: String,
    next: Option<Box<Cause>>,
}

impl Cause {
    fn chain(causes: Vec<String>) -> Option<Self> {
        causes.into_iter().rev().fold(None, |next, text| {
            Some(Self {
                text,
                next: next.map(Box::new),
            })
        })
    }
}

impl fmt::Display for Cause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl std::error::Error for Cause {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.next
            .as_deref()
            .map(|next| next as &(dyn std::error::Error + 'static))
    }
}

impl fmt::Debug for Shown {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl fmt::Display for Shown {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Shown {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.cause
            .as_ref()
            .map(|cause| cause as &(dyn std::error::Error + 'static))
    }
}

impl Diagnostic for Shown {
    fn severity(&self) -> Option<miette::Severity> {
        Some(self.severity)
    }

    fn source_code(&self) -> Option<&dyn miette::SourceCode> {
        self.source
            .as_ref()
            .map(|source| source as &dyn miette::SourceCode)
    }

    fn labels(&self) -> Option<Box<dyn Iterator<Item = LabeledSpan> + '_>> {
        if self.labels.is_empty() {
            return None;
        }
        Some(Box::new(self.labels.iter().cloned()))
    }

    fn related(&self) -> Option<Box<dyn Iterator<Item = &dyn Diagnostic> + '_>> {
        if self.related.is_empty() {
            return None;
        }
        Some(Box::new(
            self.related.iter().map(|shown| shown as &dyn Diagnostic),
        ))
    }
}
