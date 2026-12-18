// The logging feature testing itself: the one place a test emits events.
use super::*;
use crate::diagnostic::{log_all, Cli, Diagnostic};
use crate::log::capture::captured;
use crate::script::tests::TempDir;
use crate::script::{self, ErrorKind};
use crate::spec::{self, DiagnosticKind, Severity};

fn seam() -> Diagnostic {
    let d = spec::Diagnostic::new(DiagnosticKind::Seam {
        wave: Some(2),
        seam: 0.4998,
    });
    Diagnostic::warning(&d, None)
}

fn no_file() -> Diagnostic {
    Diagnostic::from(&script::Error::from(ErrorKind::NoFile {
        kind: "wave".to_string(),
        name: "saw".to_string(),
        have: vec!["sine".to_string(), "square".to_string()],
        stock: Some("wave/saw.lua".to_string()),
    }))
}

fn log_kind() -> Diagnostic {
    let d = spec::Diagnostic::new(DiagnosticKind::Log {
        severity: Severity::Warn,
        message: "bright".to_string(),
    });
    Diagnostic::warning(&d, None)
}

#[test]
fn each_unlogged_diagnostic_is_one_event() {
    let events = captured(|| log_all(&[seam(), no_file()]));
    let kinds: Vec<_> = events.iter().map(|e| e.field("kind")).collect();
    assert_eq!(kinds, [Some("seam"), Some("no_file")]);
    assert!(events.iter().all(|e| e.target == TARGET));
}

#[test]
fn a_kind_logs_its_own_data_as_flat_fields() {
    let events = captured(|| log_all(&[seam()]));
    assert_eq!(events[0].field("seam"), Some("0.4998"));
    assert_eq!(events[0].field("wave"), Some("2"));
    assert_eq!(events[0].severity, Severity::Warn);
}

#[test]
fn an_error_logs_at_error_with_its_help() {
    let d = no_file();
    let events = captured(|| log_all(std::slice::from_ref(&d)));
    assert_eq!(events[0].severity, Severity::Error);
    assert_eq!(events[0].field("name"), Some("saw"));
    assert_eq!(events[0].field("stock"), Some("wave/saw.lua"));
    assert_eq!(events[0].field("help"), Some(d.help.join("; ").as_str()));
    assert_eq!(events[0].message, d.message);
}

#[test]
fn a_placed_diagnostic_logs_its_file_line_and_column() {
    let dir = TempDir::new("events-place");
    let file = dir.join("scene.lua");
    std::fs::write(&file, "local pad = synth.instrument({ release = 0 })\n").unwrap();
    let mut d = spec::Diagnostic::new(DiagnosticKind::ReleaseZero);
    d.at = Some(format!("{}:1", file.display()));
    let file = file.display().to_string();
    let events = captured(|| log_all(&[Diagnostic::warning(&d, None)]));
    assert_eq!(events[0].field("kind"), Some("release_zero"));
    assert_eq!(events[0].field("file"), Some(file.as_str()));
    assert_eq!(events[0].field("line"), Some("1"));
    let col = "local pad = synth.instrument({ ".len() + 1;
    assert_eq!(events[0].field("col"), Some(col.to_string().as_str()));
}

#[test]
fn a_cli_notice_logs_its_fields() {
    let d = Diagnostic::from(Cli::NotRemoved {
        folder: "/x".to_string(),
        error: "busy".to_string(),
    });
    let events = captured(|| log_all(&[d]));
    assert_eq!(events[0].field("kind"), Some("not_removed"));
    assert_eq!(events[0].field("folder"), Some("/x"));
    assert_eq!(events[0].field("error"), Some("busy"));
}

#[test]
fn a_logged_diagnostic_is_not_logged_again() {
    assert!(captured(|| log_all(&[log_kind(), Diagnostic::fallback("wave/sine.lua")])).is_empty());
}

#[test]
fn a_missing_file_logs_its_os_error_as_a_field() {
    let d = Diagnostic::from(&script::Error::from(ErrorKind::NoHomeFile {
        name: "scene/default".to_string(),
        looked: vec!["/x/scene/default.lua".into()],
        have: Some(Vec::new()),
        error: Some("No such file or directory (os error 2)".to_string()),
    }));
    let events = captured(|| log_all(&[d]));
    assert_eq!(events[0].field("kind"), Some("no_home_file"));
    assert_eq!(
        events[0].field("error"),
        Some("No such file or directory (os error 2)")
    );
    assert_eq!(events[0].field("looked"), Some("/x/scene/default.lua"));
}

#[test]
fn a_logged_message_carries_no_place() {
    let mut low = spec::Diagnostic::new(DiagnosticKind::LowPeak {
        wave: None,
        peak: 0.3,
    });
    low.at = Some("m.lua:6".to_string());
    let placed = Diagnostic::warning(&low, Some("m.lua:5"));
    let named = Diagnostic::warning(&low, Some("filter"));
    let events = captured(|| log_all(&[placed.clone(), named.clone()]));
    assert_eq!(events[0].message, placed.message);
    assert_eq!(events[1].message, format!("filter: {}", named.message));
}

#[test]
fn an_f32_logs_its_shortest_form() {
    let dc = Diagnostic::warning(
        &spec::Diagnostic::new(DiagnosticKind::DcOffset {
            wave: None,
            dc: 0.2,
        }),
        None,
    );
    let above = Diagnostic::warning(
        &spec::Diagnostic::new(DiagnosticKind::CutoffAbove {
            cutoff: 90000.0,
            ceiling: f64::from(23520.0005_f32),
            sample_rate: 48000,
        }),
        None,
    );
    let events = captured(|| log_all(&[dc, above]));
    assert_eq!(events[0].field("dc"), Some("0.2"));
    assert_eq!(events[1].field("ceiling"), Some("23520.0"));
}
