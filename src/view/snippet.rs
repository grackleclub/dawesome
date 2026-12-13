//! Errors and warnings as miette draws them for a person at the keys, each
//! under the scene line it names when that file can be read.

use std::fmt;
use std::io::IsTerminal;

use miette::{Diagnostic, GraphicalReportHandler, GraphicalTheme, LabeledSpan, NamedSource};

use crate::script::{self, At};
use crate::spec::{self, DiagnosticKind, Scene, Severity};

/// `error` drawn for stderr.
pub fn error(error: &script::Error) -> String {
    let shown = Shown::new(
        error,
        error.to_string(),
        miette::Severity::Error,
        error.at(),
        MADE,
    );
    draw(&shown, color())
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
    let message = match about {
        Some(about) => format!("{about}: {}", diagnostic.text()),
        None => diagnostic.text(),
    };
    let severity = match diagnostic.severity() {
        Severity::Debug | Severity::Info => miette::Severity::Advice,
        Severity::Warn => miette::Severity::Warning,
        Severity::Error => miette::Severity::Error,
    };
    let at = diagnostic.at.as_deref().map(At::parse);
    let label = match diagnostic.kind {
        DiagnosticKind::Log(_) => "logged here",
        _ => MADE,
    };
    let mut shown = Shown::new(diagnostic, message, severity, at.as_ref(), label);
    shown.code = Some(diagnostic.kind.label());
    draw(&shown, color)
}

/// What the line an error or warning names did.
const MADE: &str = "made here";

/// Escape codes only for a terminal, and never under `NO_COLOR`.
fn color() -> bool {
    std::io::stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty())
}

fn draw(shown: &Shown<'_>, color: bool) -> String {
    let theme = match color {
        true => GraphicalTheme::unicode(),
        false => GraphicalTheme::unicode_nocolor(),
    };
    let mut out = String::new();
    // only a fmt::Write into a String, which cannot fail
    let _ = GraphicalReportHandler::new_themed(theme).render_report(&mut out, shown);
    out
}

/// A diagnostic with the line it names attached, which the library leaves
/// out so it reads no file it was not asked to.
struct Shown<'a> {
    inner: &'a dyn Diagnostic,
    message: String,
    code: Option<&'static str>,
    severity: miette::Severity,
    source: Option<NamedSource<String>>,
    label: Option<LabeledSpan>,
}

impl<'a> Shown<'a> {
    fn new(
        inner: &'a dyn Diagnostic,
        message: String,
        severity: miette::Severity,
        at: Option<&At>,
        label: &'static str,
    ) -> Self {
        let mut shown = Self {
            inner,
            message,
            code: None,
            severity,
            source: None,
            label: None,
        };
        let Some((at, line)) = at.and_then(|at| Some((at, at.line?))) else {
            return shown;
        };
        let Ok(text) = std::fs::read_to_string(&at.file) else {
            return shown;
        };
        if let Some((start, len)) = span(&text, line) {
            shown.label = Some(LabeledSpan::at(start..start + len, label));
            shown.source = Some(NamedSource::new(&at.file, text));
        }
        shown
    }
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
        self.inner.source()
    }
}

impl Diagnostic for Shown<'_> {
    fn code<'b>(&'b self) -> Option<Box<dyn fmt::Display + 'b>> {
        match self.code {
            Some(code) => Some(Box::new(code)),
            None => self.inner.code(),
        }
    }

    fn severity(&self) -> Option<miette::Severity> {
        Some(self.severity)
    }

    fn help<'b>(&'b self) -> Option<Box<dyn fmt::Display + 'b>> {
        self.inner.help()
    }

    fn source_code(&self) -> Option<&dyn miette::SourceCode> {
        self.source
            .as_ref()
            .map(|source| source as &dyn miette::SourceCode)
    }

    fn labels(&self) -> Option<Box<dyn Iterator<Item = LabeledSpan> + '_>> {
        let label = self.label.clone()?;
        Some(Box::new(std::iter::once(label)))
    }
}

#[cfg(test)]
mod tests;
