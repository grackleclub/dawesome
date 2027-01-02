//! One value for everything dawesome tells a person went wrong or looks
//! wrong: scene errors and warnings, command errors, and CLI notices.

use crate::script;
use crate::spec::{self, Severity, StreamName};

mod cli;
mod column;
mod convert;
mod path;

pub use path::shown as path_shown;
pub mod events;

pub use cli::Cli;

/// The event name of a log event the sink also draws, so stderr leaves it
/// out under -v.
pub const DRAWN: &str = "drawn";
pub use column::{call, column};

/// What a diagnostic came from, kept whole so each kind logs its own data.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum Source {
    Script(script::ErrorKind),
    Scene(spec::DiagnosticKind),
    Cli(Cli),
    /// a stock file the home folder lacked, so the built-in copy stood in
    Fallback {
        file: String,
    },
}

/// A problem, where it is, and what to do about it.
#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub severity: Severity,
    pub source: Source,
    /// without its place or what it is `about`, which the renderer shows
    /// when no snippet does
    pub message: String,
    /// what it is about, such as an instrument's label
    pub about: Option<String>,
    /// the kind of value it is about, such as `wave` or `envelope`
    pub noun: Option<&'static str>,
    /// the kind of value that made it, such as the `osc` a wave is in
    pub owner: Option<&'static str>,
    /// each underlying error, outermost first
    pub causes: Vec<String>,
    /// what grouping goes by
    pub place: Option<Place>,
    /// every line to label, the primary place's included
    pub related: Vec<Related>,
    pub help: Vec<String>,
    /// what a fold of this kind lists, one line each
    pub items: Vec<String>,
    /// already a log event where it happened, so the sink skips it
    pub logged: bool,
}

/// A line in a file, and the field on it to point at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub file: String,
    pub line: Option<u32>,
    pub field: Option<String>,
    /// the constructor that made the value, to point at when no field is
    /// on the line, as `daw.input.keyboard`; ending in `.` for a family,
    /// as `daw.filter.`
    pub call: Option<&'static str>,
}

/// A labelled line and the part it played.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Related {
    pub place: Place,
    pub label: String,
    pub role: Role,
}

/// What a related place was, which names its file in a heading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Role {
    /// a value a constructor made, by name when the path names it
    Made(Option<String>),
    /// where the error was raised or the missing thing was needed
    Failed,
    /// a frame of a runtime error's traceback
    Called,
    /// a `daw.log` call
    Logged,
}

impl Place {
    /// Where `field`'s value starts on the line, counted from 1 in chars,
    /// when the file reads and the line shows it.
    pub fn col(&self) -> Option<u32> {
        let line = self.line? as usize;
        let text = std::fs::read_to_string(&self.file).ok()?;
        let content = text.lines().nth(line.checked_sub(1)?)?;
        let range = self.span(content)?;
        u32::try_from(content[..range.start].chars().count() + 1).ok()
    }

    fn at(at: &script::At, field: Option<String>) -> Self {
        Self {
            file: at.file.clone(),
            line: at.line,
            field,
            call: None,
        }
    }

    /// The span to label on `line`: the field and its value, else the
    /// constructor's call.
    pub fn span(&self, line: &str) -> Option<std::ops::Range<usize>> {
        self.field
            .as_deref()
            .and_then(|field| column(line, field))
            .or_else(|| self.call.and_then(|name| column::call(line, name)))
    }
}

impl Diagnostic {
    fn new(severity: Severity, source: Source, message: String) -> Self {
        Self {
            severity,
            source,
            message,
            about: None,
            noun: None,
            owner: None,
            causes: Vec::new(),
            place: None,
            related: Vec::new(),
            help: Vec::new(),
            items: Vec::new(),
            logged: false,
        }
    }

    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help.push(help.into());
        self
    }

    /// The diagnostic at `place`, labelled `label` there.
    pub fn placed(mut self, place: Place, label: impl Into<String>) -> Self {
        self.related.push(Related {
            place: place.clone(),
            label: label.into(),
            role: Role::Failed,
        });
        self.place = Some(place);
        self
    }

    pub fn with_item(mut self, item: impl Into<String>) -> Self {
        self.items.push(item.into());
        self
    }

    /// A scene warning, led by what it is `about`, such as an instrument.
    pub fn warning(diagnostic: &spec::Diagnostic, about: Option<&str>) -> Self {
        let kind = &diagnostic.kind;
        let mut d = Self::new(
            diagnostic.severity(),
            Source::Scene(kind.clone()),
            diagnostic.text(),
        );
        d.about = about.map(str::to_string);
        d.noun = convert::noun(kind);
        d.owner = convert::owner(kind);
        if let Some(at) = diagnostic.at.as_deref().map(script::At::parse) {
            let (label, role) = match (kind, d.noun) {
                (spec::DiagnosticKind::Log { .. }, _) => ("logged here".to_string(), Role::Logged),
                (_, Some(noun)) => (format!("this {noun}"), Role::Made(None)),
                (_, None) => ("made here".to_string(), Role::Made(None)),
            };
            let place = Place {
                call: convert::call(kind),
                ..Place::at(&at, convert::field(kind))
            };
            d.related.push(Related {
                place: place.clone(),
                label,
                role,
            });
            d.place = Some(place);
        }
        d.logged = matches!(kind, spec::DiagnosticKind::Log { .. });
        d
    }

    /// The built-in copy of the stock `file` stood in for the missing one.
    pub fn fallback(file: &str) -> Self {
        let mut d = Self::new(
            Severity::Warn,
            Source::Fallback {
                file: file.to_string(),
            },
            "stock file missing; using the built-in copy".to_string(),
        )
        .with_item(file)
        .with_help(script::SYNC);
        d.logged = true;
        d
    }
}

/// Logs each diagnostic, then draws them all on stderr.
pub fn report(diagnostics: &[Diagnostic]) {
    report_in(diagnostics, 1);
}

/// As [`report`], for diagnostics from `files` files, in file order.
pub fn report_in(diagnostics: &[Diagnostic], files: usize) {
    log_all(diagnostics);
    crate::view::diagnostics::emit_in(diagnostics, files);
}

/// One event per diagnostic not already logged where it happened.
pub(crate) fn log_all(diagnostics: &[Diagnostic]) {
    for d in diagnostics.iter().filter(|d| !d.logged) {
        events::logged(d);
    }
}

/// What a finished `play` heard go wrong, from the device's counts.
pub fn played(snap: &crate::audio::Snapshot) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    let late = snap.overruns + snap.input_overruns;
    if late > 0 {
        found.push(
            Diagnostic::from(Cli::Overruns {
                count: late,
                buffer: snap.buffer_frames,
            })
            .with_help("dawesome edit settings (raise buffer.size)"),
        );
    }
    if snap.stalls > 0 {
        found.push(Diagnostic::from(Cli::Stalls { count: snap.stalls }).with_help("dawesome log"));
    }
    let errors = snap.errors + snap.input_audio_errors;
    if errors > 0 {
        found.push(Diagnostic::from(Cli::DeviceErrors { count: errors }).with_help("dawesome log"));
    }
    for (stream, realtime, demotions) in [
        (StreamName::OutputAudio, snap.realtime, snap.demotions),
        (
            StreamName::InputAudio,
            snap.input_realtime,
            snap.input_demotions,
        ),
    ] {
        if realtime == crate::audio::Realtime::Refused {
            found.push(Diagnostic::from(Cli::NotRealtime { stream }).with_help("dawesome doctor"));
        }
        if demotions > 0 {
            found.push(
                Diagnostic::from(Cli::RealtimeDemoted {
                    stream,
                    count: demotions,
                })
                .with_help("dawesome log"),
            );
        }
    }
    found
}

/// Every warning in `scene` at warn or above, then each stock fallback.
pub fn scene(scene: &spec::Scene) -> Vec<Diagnostic> {
    let warnings = scene
        .every()
        .filter(|(_, d)| d.severity() >= Severity::Warn)
        .map(|(about, d)| Diagnostic::warning(d, about));
    let fallbacks = scene
        .fallbacks
        .iter()
        .map(|file| Diagnostic::fallback(file));
    warnings.chain(fallbacks).collect()
}

/// A failed command's error: the scene error it is, after what the scene
/// warned of before it failed, else a placeless command error with its
/// chain as causes.
pub fn from_error(error: &anyhow::Error) -> Vec<Diagnostic> {
    // the error itself, not one under context, which drawing only the
    // scene error would drop
    let scene = match (**error).downcast_ref::<crate::session::Error>() {
        Some(crate::session::Error::Scene(scene)) => Some(scene),
        _ => (**error).downcast_ref::<script::Error>(),
    };
    if let Some(scene) = scene {
        let logged = scene
            .logged()
            .iter()
            .filter(|d| d.severity() >= Severity::Warn)
            .map(|d| Diagnostic::warning(d, None));
        let fell_back = scene
            .fell_back()
            .iter()
            .map(|file| Diagnostic::fallback(file));
        return logged
            .chain(fell_back)
            .chain([Diagnostic::from(scene)])
            .collect();
    }
    let mut d = Diagnostic::from(Cli::Command {
        error: format!("{error:#}"),
    });
    d.message = error.to_string();
    d.causes = error.chain().skip(1).map(ToString::to_string).collect();
    vec![d]
}

impl From<Cli> for Diagnostic {
    fn from(cli: Cli) -> Self {
        let message = cli.to_string();
        Self::new(cli.severity(), Source::Cli(cli), message)
    }
}

#[cfg(test)]
mod tests;
