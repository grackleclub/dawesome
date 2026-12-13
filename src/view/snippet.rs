//! Errors and warnings as miette draws them for a person at the keys, each
//! under the scene line it names when that file can be read.

use std::fmt;
use std::io::IsTerminal;

use miette::{Diagnostic, GraphicalReportHandler, GraphicalTheme, LabeledSpan, NamedSource};

use crate::script::{self, At, PathSegment};
use crate::spec::{self, DiagnosticKind, Scene, Severity};

/// `error` drawn for stderr, with a label on each value in its path a
/// constructor made, outermost first.
pub fn error(error: &script::Error) -> String {
    error_drawn(error, color())
}

fn error_drawn(error: &script::Error, color: bool) -> String {
    let mut places: Vec<Place> = error
        .places()
        .map(|(path, at)| {
            let name = match path.last() {
                Some(PathSegment::Instrument(label)) => format!("`{label}`"),
                _ => script::path_text(path),
            };
            Place::made(Some(name), at.clone())
        })
        .collect();
    if let Some(at) = error.at() {
        if !places.iter().any(|place| place.at == *at) {
            places.push(Place::made(None, at.clone()));
        }
    }
    let message = Message {
        placed: error.to_string(),
        unplaced: error.unplaced(),
    };
    let primary = error.at().map(|at| at.file.as_str());
    let shown = Shown::new(
        Some(error),
        message,
        miette::Severity::Error,
        &places,
        primary,
    );
    draw(&shown, color)
}

/// Every diagnostic in `scene` at `warn` or above, drawn for stderr.
pub fn warnings(scene: &Scene) -> String {
    let reports = scene.reports.iter().flat_map(|(name, report)| {
        report
            .diagnostics
            .iter()
            .map(move |d| (Some(name.as_str()), d))
    });
    let filter = scene
        .filter_report
        .iter()
        .flat_map(|report| report.diagnostics.iter().map(|d| (Some("filter"), d)));
    let scene_wide = scene
        .tuning_diagnostics
        .iter()
        .chain(&scene.diagnostics)
        .chain(&scene.logged)
        .map(|d| (None, d));
    let color = color();
    reports
        .chain(filter)
        .chain(scene_wide)
        .filter(|(_, d)| d.severity() >= Severity::Warn)
        .map(|(about, d)| diagnostic(d, about, color))
        .collect()
}

/// `diagnostic`, led by what it is `about`, such as an instrument's label.
fn diagnostic(diagnostic: &spec::Diagnostic, about: Option<&str>, color: bool) -> String {
    let unplaced = match about {
        Some(about) => format!("{about}: {}", diagnostic.text()),
        None => diagnostic.text(),
    };
    let message = Message {
        placed: match &diagnostic.at {
            Some(at) => format!("{at}: {unplaced}"),
            None => unplaced.clone(),
        },
        unplaced,
    };
    let severity = match diagnostic.severity() {
        Severity::Debug | Severity::Info => miette::Severity::Advice,
        Severity::Warn => miette::Severity::Warning,
        Severity::Error => miette::Severity::Error,
    };
    let did = match diagnostic.kind {
        DiagnosticKind::Log(_) => "logged",
        _ => MADE,
    };
    let places: Vec<_> = diagnostic
        .at
        .as_deref()
        .map(|at| Place {
            name: None,
            at: At::parse(at),
            did,
        })
        .into_iter()
        .collect();
    let mut shown = Shown::new(Some(diagnostic), message, severity, &places, None);
    shown.code = Some(diagnostic.kind.label());
    draw(&shown, color)
}

/// Escape codes only for a terminal, and never under `NO_COLOR`.
fn color() -> bool {
    std::io::stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty())
}

fn draw(shown: &Shown<'_>, color: bool) -> String {
    let mut theme = match color {
        true => GraphicalTheme::unicode(),
        false => GraphicalTheme::unicode_nocolor(),
    };
    theme.characters.advice = "ℹ".into();
    let handler = GraphicalReportHandler::new_themed(theme).with_show_related_as_nested(true);
    let mut out = String::new();
    // only a fmt::Write into a String, which cannot fail
    let _ = handler.render_report(&mut out, shown);
    out
}

/// A line a snippet labels: what was done there, to what when the path
/// names it.
struct Place {
    name: Option<String>,
    at: At,
    /// `made` by a constructor, or `logged` by the scene
    did: &'static str,
}

const MADE: &str = "made";

impl Place {
    fn made(name: Option<String>, at: At) -> Self {
        Self {
            name,
            at,
            did: MADE,
        }
    }
}

/// A message with its place, for when no snippet shows the place, and
/// without it.
struct Message {
    placed: String,
    unplaced: String,
}

/// A diagnostic with the lines it names attached, which the library leaves
/// out so it reads no file it was not asked to. Lines in a file other than
/// the error's own are drawn as related diagnostics, one per file.
struct Shown<'a> {
    inner: Option<&'a dyn Diagnostic>,
    message: String,
    code: Option<&'static str>,
    severity: miette::Severity,
    source: Option<NamedSource<String>>,
    labels: Vec<LabeledSpan>,
    related: Vec<Shown<'a>>,
}

impl<'a> Shown<'a> {
    /// `places` are labelled in order; `primary` is the file whose lines
    /// go under the message itself, else the first file named.
    fn new(
        inner: Option<&'a dyn Diagnostic>,
        message: Message,
        severity: miette::Severity,
        places: &[Place],
        primary: Option<&str>,
    ) -> Self {
        let mut files: Vec<&str> = Vec::new();
        for place in places {
            if !files.contains(&place.at.file.as_str()) {
                files.push(&place.at.file);
            }
        }
        if let Some(index) = primary.and_then(|file| files.iter().position(|f| *f == file)) {
            let file = files.remove(index);
            files.insert(0, file);
        }
        let mut shown = Self {
            inner,
            message: message.placed,
            code: None,
            severity,
            source: None,
            labels: Vec::new(),
            related: Vec::new(),
        };
        for (n, file) in files.into_iter().enumerate() {
            let Some((source, labels)) = snippet(file, places) else {
                continue;
            };
            if n == 0 {
                shown.source = Some(source);
                shown.labels = labels;
                // the snippet's header names the file and line
                shown.message.clone_from(&message.unplaced);
            } else {
                shown.related.push(Self {
                    inner: None,
                    message: made_in(file, places),
                    code: None,
                    severity: miette::Severity::Advice,
                    source: Some(source),
                    labels,
                    related: Vec::new(),
                });
            }
        }
        shown
    }
}

/// What `places` names in `file`, as `` `lead` is made in lead.lua ``.
fn made_in(file: &str, places: &[Place]) -> String {
    let names: Vec<&str> = places
        .iter()
        .filter(|place| place.at.file == file)
        .filter_map(|place| place.name.as_deref())
        .collect();
    match names.as_slice() {
        [] => format!("made in {file}"),
        [name] => format!("{name} is made in {file}"),
        names => format!("{} are made in {file}", names.join(", ")),
    }
}

/// `file`, and a label on each of its lines `places` names, when it can be
/// read and holds at least one of them.
fn snippet(file: &str, places: &[Place]) -> Option<(NamedSource<String>, Vec<LabeledSpan>)> {
    let text = std::fs::read_to_string(file).ok()?;
    let labels: Vec<_> = places
        .iter()
        .filter(|place| place.at.file == file)
        .filter_map(|place| {
            let (start, len) = span(&text, place.at.line?)?;
            let label = match &place.name {
                Some(name) => format!("{name} {} here", place.did),
                None => format!("{} here", place.did),
            };
            Some(LabeledSpan::at(start..start + len, label))
        })
        .collect();
    if labels.is_empty() {
        return None;
    }
    Some((NamedSource::new(file, text), labels))
}

/// Where line `line` (from 1) of `text` starts, and its length without its
/// line ending.
fn span(text: &str, line: u32) -> Option<(usize, usize)> {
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

impl fmt::Debug for Shown<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl fmt::Display for Shown<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Shown<'_> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.inner?.source()
    }
}

impl Diagnostic for Shown<'_> {
    fn code<'b>(&'b self) -> Option<Box<dyn fmt::Display + 'b>> {
        match self.code {
            Some(code) => Some(Box::new(code)),
            None => self.inner?.code(),
        }
    }

    fn severity(&self) -> Option<miette::Severity> {
        Some(self.severity)
    }

    fn help<'b>(&'b self) -> Option<Box<dyn fmt::Display + 'b>> {
        self.inner?.help()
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

#[cfg(test)]
mod tests;
