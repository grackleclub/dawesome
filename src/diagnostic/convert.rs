use std::error::Error as _;

use super::{Diagnostic, Place, Related, Role, Source};
use crate::script::{self, ErrorKind, PathSegment};
use crate::spec::{DiagnosticKind, Severity};

/// A label on each value in the error's path a constructor made, outermost
/// first, then where it failed, then each traceback frame.
impl From<&script::Error> for Diagnostic {
    fn from(error: &script::Error) -> Self {
        let kind = error.kind();
        let mut d = Diagnostic::new(
            Severity::Error,
            Source::Script(kind.clone()),
            error.unplaced(),
        );
        let field = error.path().iter().rev().find_map(|segment| match segment {
            PathSegment::Field(name) => Some(name.clone()),
            _ => None,
        });
        let mut related: Vec<Related> = error
            .places()
            .map(|(path, at)| {
                let name = match path.last() {
                    Some(PathSegment::Instrument(label)) => format!("`{label}`"),
                    _ => script::path_text(path),
                };
                made(Some(name), Place::at(at, None))
            })
            .collect();
        if let Some(at) = error.at() {
            let place = Place::at(at, field);
            match related
                .iter_mut()
                .find(|r| r.place.file == place.file && r.place.line == place.line)
            {
                Some(r) => r.place.field.clone_from(&place.field),
                None => related.push(match kind {
                    ErrorKind::Runtime { .. } | ErrorKind::Fault { .. } => {
                        failed(place.clone(), "failed here")
                    }
                    ErrorKind::StockMissing { .. } => failed(place.clone(), "needed here"),
                    // a lookup by path, not a construction
                    ErrorKind::NoFile { .. } => failed(place.clone(), "used here"),
                    _ => made(None, place.clone()),
                }),
            }
            d.place = Some(place);
        }
        if let ErrorKind::Runtime { traceback, .. } | ErrorKind::Fault { traceback, .. } = kind {
            related.extend(traceback.iter().map(|frame| Related {
                place: Place::at(&frame.at, None),
                label: frame.function.clone(),
                role: Role::Called,
            }));
        }
        d.related = related;
        d.help.extend(kind.help());
        let mut cause = error.source();
        while let Some(source) = cause {
            d.causes.push(source.to_string());
            cause = source.source();
        }
        d
    }
}

fn made(name: Option<String>, place: Place) -> Related {
    let label = match &name {
        Some(name) => format!("{name} made here"),
        None => "made here".to_string(),
    };
    Related {
        place,
        label,
        role: Role::Made(name),
    }
}

fn failed(place: Place, label: &str) -> Related {
    Related {
        place,
        label: label.to_string(),
        role: Role::Failed,
    }
}

/// The field a warning is about, to point at on its constructor's line.
pub(super) fn field(kind: &DiagnosticKind) -> Option<String> {
    match kind {
        DiagnosticKind::WaveClamped { .. }
        | DiagnosticKind::Seam { .. }
        | DiagnosticKind::DcOffset { .. }
        | DiagnosticKind::NoRisingZero { .. }
        | DiagnosticKind::LowPeak { .. } => Some("waveforms".to_string()),
        DiagnosticKind::SlopeClamped { .. } => Some("slopes".to_string()),
        DiagnosticKind::LfoClamped { .. } => Some("position_mod".to_string()),
        DiagnosticKind::CurveClamped { field, .. } | DiagnosticKind::OneWaveform { field } => {
            Some((*field).to_string())
        }
        DiagnosticKind::ReleaseZero => Some("release".to_string()),
        DiagnosticKind::CutoffAbove { .. } | DiagnosticKind::CutoffBelow { .. } => {
            Some("cutoff".to_string())
        }
        _ => None,
    }
}

/// The kind of value a warning is about, to name it by.
pub(super) fn noun(kind: &DiagnosticKind) -> Option<&'static str> {
    match kind {
        DiagnosticKind::WaveClamped { .. }
        | DiagnosticKind::Seam { .. }
        | DiagnosticKind::DcOffset { .. }
        | DiagnosticKind::NoRisingZero { .. }
        | DiagnosticKind::LowPeak { .. } => Some("wave"),
        DiagnosticKind::OneWaveform { .. }
        | DiagnosticKind::SlopeClamped { .. }
        | DiagnosticKind::LfoClamped { .. } => Some("osc"),
        DiagnosticKind::ReleaseZero | DiagnosticKind::CurveClamped { .. } => Some("envelope"),
        DiagnosticKind::CutoffAbove { .. } | DiagnosticKind::CutoffBelow { .. } => Some("filter"),
        DiagnosticKind::AboveNyquist { .. } => Some("tuning"),
        DiagnosticKind::Instruments { .. } => Some("scene"),
        DiagnosticKind::KeyboardUnconnected | DiagnosticKind::KeyTaken { .. } => Some("keyboard"),
        DiagnosticKind::MidiUnconnected => Some("midi input"),
        DiagnosticKind::LeftOut { .. } => Some("instrument"),
        DiagnosticKind::Log { .. } => None,
    }
}

/// The kind of value that made the one a warning is about: the `osc` a
/// wave is in, or the value itself.
pub(super) fn owner(kind: &DiagnosticKind) -> Option<&'static str> {
    match kind {
        DiagnosticKind::WaveClamped { .. }
        | DiagnosticKind::Seam { .. }
        | DiagnosticKind::DcOffset { .. }
        | DiagnosticKind::NoRisingZero { .. }
        | DiagnosticKind::LowPeak { .. } => Some("osc"),
        kind => noun(kind),
    }
}

/// The constructor that made the value a warning is about.
pub(super) fn call(kind: &DiagnosticKind) -> Option<&'static str> {
    match owner(kind)? {
        "osc" => Some("daw.osc"),
        "envelope" => Some("daw.envelope"),
        "filter" => Some("daw.filter."),
        "keyboard" => Some("daw.input.keyboard"),
        "midi input" => Some("daw.input.midi"),
        "scene" => Some("daw.scene"),
        _ => None,
    }
}
