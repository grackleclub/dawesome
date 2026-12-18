use super::*;
use crate::diagnostic::{Cli, Diagnostic, Place};
use crate::spec::{self, DiagnosticKind, Severity};

/// A scene warning of `kind` at `file:line`, about `field` when given.
fn placed(kind: DiagnosticKind, line: u32, field: Option<&str>) -> Diagnostic {
    let mut d = Diagnostic::warning(&spec::Diagnostic::new(kind), None);
    d.place = Some(Place {
        file: "scene/bad.lua".to_string(),
        line: Some(line),
        field: field.map(str::to_string),
        call: None,
    });
    d
}

#[test]
fn column_spans_the_field_and_its_value() {
    let line = "\tplay = { synth.sequence({ steps = 4, division = -1 }) },";
    let range = column(line, "steps").unwrap();
    assert_eq!(&line[range], "steps = 4");
    let range = column(line, "division").unwrap();
    assert_eq!(&line[range], "division = -1");
}

#[test]
fn column_spans_a_nested_value_whole() {
    let line = "\tenvelope = synth.envelope({ attack = 1, decay = 2 }), bpm = 3";
    let range = column(line, "envelope").unwrap();
    assert_eq!(
        &line[range],
        "envelope = synth.envelope({ attack = 1, decay = 2 })"
    );
}

#[test]
fn column_matches_whole_words_only() {
    assert_eq!(column("\tsample_rate = 1,", "rate"), None);
    assert_eq!(column("\trates = 1,", "rate"), None);
}

#[test]
fn column_is_none_when_the_field_is_absent() {
    assert_eq!(column("\tbpm = 120,", "steps"), None);
    assert_eq!(column("\tlocal steps", "steps"), None);
}

#[test]
fn diagnostics_on_one_line_share_a_group() {
    let ds = [
        placed(DiagnosticKind::ReleaseZero, 7, Some("steps")),
        placed(DiagnosticKind::ReleaseZero, 6, Some("bpm")),
        placed(DiagnosticKind::KeyboardUnconnected, 7, Some("division")),
    ];
    let sizes: Vec<_> = groups(&ds).iter().map(|g| g.members.len()).collect();
    assert_eq!(sizes, [2, 1]);
}

#[test]
fn placeless_warnings_of_one_kind_fold() {
    let ds: Vec<_> = (0..500)
        .map(|n| Diagnostic::fallback(&format!("wave/w{n}.lua")))
        .collect();
    let g = groups(&ds);
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].members.len(), 500);
}

#[test]
fn placeless_diagnostics_of_different_kinds_stay_apart() {
    let ds = [
        Diagnostic::from(Cli::TokenRejected),
        Diagnostic::from(Cli::FoldersKept),
        Diagnostic::from(Cli::TokenRejected),
    ];
    let sizes: Vec<_> = groups(&ds).iter().map(|g| g.members.len()).collect();
    assert_eq!(sizes, [2, 1]);
}

#[test]
fn a_group_is_as_serious_as_its_worst_member() {
    let ds = [
        placed(DiagnosticKind::ReleaseZero, 7, None),
        Diagnostic {
            severity: Severity::Error,
            ..placed(DiagnosticKind::ReleaseZero, 7, None)
        },
    ];
    assert_eq!(groups(&ds)[0].severity, Severity::Error);
}

#[test]
fn a_fold_offers_its_help_once() {
    let ds = [
        Diagnostic::fallback("wave/square.lua"),
        Diagnostic::fallback("wave/saw.lua"),
    ];
    assert_eq!(fold_help(&groups(&ds)[0]), [crate::script::SYNC]);
}

#[test]
fn a_fold_offers_only_its_first_members_help() {
    let ds = [
        Diagnostic::from(Cli::TokenRejected).with_help("one"),
        Diagnostic::from(Cli::TokenRejected).with_help("two"),
    ];
    assert_eq!(fold_help(&groups(&ds)[0]), ["one"]);
}

#[test]
fn a_group_is_named_for_what_its_members_are_about() {
    let wave = || {
        placed(
            DiagnosticKind::Seam {
                wave: None,
                seam: 0.5,
            },
            2,
            None,
        )
    };
    let dc = placed(
        DiagnosticKind::DcOffset {
            wave: None,
            dc: 0.2,
        },
        2,
        None,
    );
    assert_eq!(noun(&groups(&[wave(), dc])[0]), Some("wave"));
    let release = placed(DiagnosticKind::ReleaseZero, 2, None);
    assert_eq!(noun(&groups(&[wave(), release])[0]), None);
}

#[test]
fn a_group_of_values_one_constructor_made_is_named_for_it() {
    let wave = placed(
        DiagnosticKind::Seam {
            wave: None,
            seam: 0.5,
        },
        6,
        None,
    );
    let position = placed(DiagnosticKind::OneWaveform { field: "position" }, 6, None);
    assert_eq!(noun(&groups(&[wave, position])[0]), Some("osc"));
    let wave = placed(
        DiagnosticKind::Seam {
            wave: None,
            seam: 0.5,
        },
        6,
        None,
    );
    let release = placed(DiagnosticKind::ReleaseZero, 6, None);
    assert_eq!(noun(&groups(&[wave, release])[0]), None);
}

#[test]
fn a_call_spans_the_constructor_and_its_arguments() {
    let line = "\tinput = { synth.input.keyboard() },";
    assert_eq!(
        &line[call(line, "synth.input.keyboard").unwrap()],
        "synth.input.keyboard()"
    );
    let line = "\tfilter = synth.filter.lowpass({ cutoff = (1 + 2) }),";
    assert_eq!(
        &line[call(line, "synth.filter.").unwrap()],
        "synth.filter.lowpass({ cutoff = (1 + 2) })"
    );
    assert_eq!(
        call(
            "\tlocal k = mysynth.input.keyboard()",
            "synth.input.keyboard"
        ),
        None
    );
    assert_eq!(
        call(
            "\tlocal k = synth.input.keyboards()",
            "synth.input.keyboard"
        ),
        None
    );
}

#[test]
fn a_hold_keeps_diagnostics_until_the_last_is_released() {
    // its own, so no other test's diagnostics land in it
    let waiting = std::sync::Mutex::new(super::Waiting::default());
    let one = [Diagnostic::from(Cli::TokenRejected)];
    assert!(!super::kept(&waiting, &one));
    super::lock(&waiting).holds = 2;
    assert!(super::kept(&waiting, &one));
    assert!(super::released(&waiting).is_empty());
    assert_eq!(super::released(&waiting).len(), 1);
    assert!(!super::kept(&waiting, &one));
}
