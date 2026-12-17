//! Errors and warnings as miette draws them for a person at the keys, each
//! under the scene line it names when that file can be read.

use std::fmt;
use std::io::IsTerminal;

use miette::{Diagnostic, GraphicalReportHandler, GraphicalTheme, LabeledSpan, NamedSource};

use std::path::PathBuf;

use crate::script::{self, At, ErrorKind, PathSegment};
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
            Place::made(Some(name), at)
        })
        .collect();
    if let Some(at) = error.at() {
        if !places.iter().any(|place| place.at == *at) {
            places.push(match error.kind() {
                ErrorKind::Runtime { .. } | ErrorKind::Fault { .. } => Place {
                    at: at.clone(),
                    label: "failed here".to_string(),
                    note: Note::Failed,
                },
                ErrorKind::StockMissing { .. } => Place {
                    at: at.clone(),
                    label: "needed here".to_string(),
                    note: Note::Failed,
                },
                // a lookup by path, not a construction
                ErrorKind::NoFile { .. } => Place {
                    at: at.clone(),
                    label: "used here".to_string(),
                    note: Note::Failed,
                },
                _ => Place::made(None, at),
            });
        }
    }
    if let ErrorKind::Runtime { traceback, .. } | ErrorKind::Fault { traceback, .. } = error.kind()
    {
        places.extend(traceback.iter().map(|frame| Place {
            at: frame.at.clone(),
            label: frame.function.clone(),
            note: Note::Called,
        }));
    }
    let message = Message {
        placed: error.to_string(),
        unplaced: error.unplaced(),
    };
    let primary = error.at().map(|at| at.file.as_str());
    let mut shown = Shown::new(
        Some(error),
        message,
        miette::Severity::Error,
        &places,
        primary,
    );
    if let Some(help) = error.kind().help() {
        shown.related.push(Shown {
            inner: None,
            message: help,
            code: None,
            severity: miette::Severity::Advice,
            source: None,
            labels: Vec::new(),
            related: Vec::new(),
        });
    }
    draw(&shown, color)
}

/// Every diagnostic in `scene` at `warn` or above, drawn for stderr.
pub fn warnings(scene: &Scene) -> String {
    let color = color();
    scene
        .every()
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
    let places: Vec<_> = diagnostic
        .at
        .as_deref()
        .map(|at| match &diagnostic.kind {
            DiagnosticKind::Log { .. } => Place {
                at: At::parse(at),
                label: "logged here".to_string(),
                note: Note::Logged,
            },
            _ => Place::made(None, &At::parse(at)),
        })
        .into_iter()
        .collect();
    let mut shown = Shown::new(Some(diagnostic), message, severity, &places, None);
    shown.code = Some(diagnostic.kind.category().label());
    draw(&shown, color)
}

/// Escape codes only for a terminal, and never under `NO_COLOR`.
fn color() -> bool {
    std::io::stderr().is_terminal()
        && std::env::var_os(crate::env::NO_COLOR).is_none_or(|v| v.is_empty())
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

/// A line to label, and what it says in a related snippet's heading when it
/// is in another file.
struct Place {
    at: At,
    label: String,
    note: Note,
}

enum Note {
    /// a value a constructor made, by name when the path names it
    Made(Option<String>),
    /// where a runtime error was raised
    Failed,
    /// a frame of a runtime error's traceback
    Called,
    /// a `synth.log` call
    Logged,
}

impl Place {
    fn made(name: Option<String>, at: &At) -> Self {
        let label = match &name {
            Some(name) => format!("{name} made here"),
            None => "made here".to_string(),
        };
        Self {
            at: at.clone(),
            label,
            note: Note::Made(name),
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
        let names = relative(&files);
        for (n, (file, name)) in files.into_iter().zip(names).enumerate() {
            let Some((source, labels)) = snippet(file, &name, places) else {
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
                    message: heading(file, &name, places),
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

/// What `places` say of `file`, shown as `name`, such as
/// `` `lead` is made in lead.lua `` or `called from lead.lua`.
fn heading(file: &str, name: &str, places: &[Place]) -> String {
    let here: Vec<&Note> = places
        .iter()
        .filter(|place| place.at.file == file)
        .map(|place| &place.note)
        .collect();
    let made: Vec<&str> = here
        .iter()
        .filter_map(|note| match note {
            Note::Made(name) => name.as_deref(),
            _ => None,
        })
        .collect();
    let mut parts = Vec::new();
    match made.as_slice() {
        [] if here.iter().any(|note| matches!(note, Note::Made(None))) => {
            parts.push(format!("made in {name}"));
        }
        [] => {}
        [one] => parts.push(format!("{one} is made in {name}")),
        many => parts.push(format!("{} are made in {name}", many.join(", "))),
    }
    if here.iter().any(|note| matches!(note, Note::Failed)) {
        parts.push(format!("failed in {name}"));
    }
    if here.iter().any(|note| matches!(note, Note::Called)) {
        parts.push(format!("called from {name}"));
    }
    parts.join("; ")
}

/// How each of `files` is shown: from the working folder when all are in
/// it, else from the deepest folder they share, so a scene in the custom
/// folder reads as `lick.lua`.
fn relative(files: &[&str]) -> Vec<String> {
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

/// `file`, shown as `name`, and a label on each of its lines `places`
/// names, when it can be read and holds at least one of them.
fn snippet(
    file: &str,
    name: &str,
    places: &[Place],
) -> Option<(NamedSource<String>, Vec<LabeledSpan>)> {
    let text = std::fs::read_to_string(file).ok()?;
    let labels: Vec<_> = places
        .iter()
        .filter(|place| place.at.file == file)
        .filter_map(|place| {
            let (start, len) = span(&text, place.at.line?)?;
            Some(LabeledSpan::at(start..start + len, place.label.clone()))
        })
        .collect();
    if labels.is_empty() {
        return None;
    }
    Some((NamedSource::new(name, text), labels))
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
