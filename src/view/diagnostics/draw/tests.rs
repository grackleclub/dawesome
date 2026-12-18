use super::source::span;
use super::*;
use crate::diagnostic::{Cli, Diagnostic, Place};
use crate::script::tests::TempDir;
use crate::script::{self, ErrorKind};
use crate::spec::{self, DiagnosticKind, Severity};

/// A scratch folder outside the working one, so files show relative to it.
fn scratch(name: &str) -> TempDir {
    TempDir::new(&format!("draw-{name}"))
}

fn warning(kind: DiagnosticKind, at: Option<String>) -> Diagnostic {
    let mut d = spec::Diagnostic::new(kind);
    d.at = at;
    Diagnostic::warning(&d, None)
}

fn error_drawn(error: &script::Error) -> String {
    draw(&[Diagnostic::from(error)], false)
}

#[test]
fn a_span_covers_one_line_without_its_ending() {
    let text = "first\r\nsecond\nthird";
    assert_eq!(span(text, 1), Some((0, 5)));
    assert_eq!(span(text, 2), Some((7, 6)));
    assert_eq!(span(text, 3), Some((14, 5)));
    assert_eq!(span(text, 4), None);
}

#[test]
fn without_color_there_are_no_escape_codes() {
    let dir = scratch("nocolor");
    let file = dir.join("scene.lua");
    std::fs::write(&file, "local pad = synth.instrument({ release = 0 })\n").unwrap();
    let ds = [
        warning(
            DiagnosticKind::ReleaseZero,
            Some(format!("{}:1", file.display())),
        ),
        Diagnostic::fallback("wave/sine.lua"),
        Diagnostic::from(Cli::Command {
            error: "x".to_string(),
        }),
    ];
    let drawn = draw(&ds, false);
    assert!(!drawn.is_empty());
    assert!(!drawn.contains('\u{1b}'), "{drawn}");
}

#[test]
fn an_unreadable_source_still_draws_every_diagnostic() {
    let d = Diagnostic::from(Cli::TokenRejected).with_help("synth update");
    let d = Diagnostic {
        place: Some(Place {
            file: "/nonexistent/scene.lua".to_string(),
            line: Some(3),
            field: None,
            call: None,
        }),
        ..d
    };
    let drawn = draw(std::slice::from_ref(&d), false);
    assert!(drawn.contains(&d.message), "{drawn}");
    assert!(drawn.contains("synth update"), "{drawn}");
}

#[test]
fn the_count_counts_errors_and_warnings() {
    let error = || {
        Diagnostic::from(Cli::Command {
            error: "x".to_string(),
        })
    };
    let warn = || Diagnostic::fallback("wave/sine.lua");
    let ds = [error(), warn(), warn(), error(), warn(), warn()];
    assert_eq!(count(&ds), (2, 4));
}

#[test]
fn a_label_points_at_the_value_on_its_line() {
    let dir = scratch("column");
    let file = dir.join("scene.lua");
    std::fs::write(&file, "local pad = synth.instrument({ release = 0 })\n").unwrap();
    let d = warning(
        DiagnosticKind::ReleaseZero,
        Some(format!("{}:1", file.display())),
    );
    let drawn = draw(&[d], false);
    let col = "local pad = synth.instrument({ ".len() + 1;
    assert!(drawn.contains(&format!("scene.lua:1:{col}]")), "{drawn}");
}

#[test]
fn a_warning_from_an_unread_file_is_drawn_without_a_snippet() {
    let d = warning(
        DiagnosticKind::ReleaseZero,
        Some("no-such-scene.lua:2".to_string()),
    );
    let drawn = draw(std::slice::from_ref(&d), false);
    assert!(
        drawn.contains(&format!("no-such-scene.lua:2: {}", d.message)),
        "{drawn}"
    );
    assert!(!drawn.contains("made here"), "{drawn}");
}

#[test]
fn a_logged_warning_shows_its_fields_where_it_was_logged() {
    let dir = scratch("log");
    let file = dir.join("scene.lua");
    std::fs::write(&file, "synth.log.warn(\"bright\", { hz = 800 })\n").unwrap();
    let mut warning = spec::Diagnostic::new(DiagnosticKind::Log {
        severity: Severity::Warn,
        message: "bright".to_string(),
    });
    warning.at = Some(format!("{}:1", file.display()));
    warning.fields = vec![("hz".to_string(), serde_json::json!(800))];
    let drawn = draw(&[Diagnostic::warning(&warning, None)], false);
    assert!(drawn.contains("bright hz=800"), "{drawn}");
    assert!(drawn.contains("logged here"), "{drawn}");
}

#[test]
fn an_error_draws_each_file_it_names() {
    let dir = scratch("files");
    std::fs::write(
        dir.join("lead.lua"),
        // not a tail call, which would drop this file's frame
        "return function(envelope)\n\tlocal lead = synth.instrument({ name = \"lead\", envelope = envelope })\n\treturn lead\nend\n",
    )
    .unwrap();
    let scene = dir.join("scene.lua");
    std::fs::write(
        &scene,
        "local swell = synth.envelope({ sustain = 2 })\n\
         local lead = require(\"lead\")(swell)\n\
         return synth.scene({ play = { synth.sequence({ steps = { lead:note(60) } }) } })\n",
    )
    .unwrap();
    let error = script::load(&scene, 48000, None, &crate::script::config_defaults())
        .err()
        .expect("loads");
    let drawn = error_drawn(&error);
    assert!(
        drawn.contains("instrument `lead`: envelope.sustain is 2"),
        "{drawn}"
    );
    assert!(drawn.contains("scene.lua:1:"), "{drawn}");
    assert!(drawn.contains("envelope made here"), "{drawn}");
    assert!(drawn.contains("lead.lua:2:1]"), "{drawn}");
    assert!(drawn.contains("`lead` made here"), "{drawn}");
    assert!(drawn.contains("`lead` is made in"), "{drawn}");
}

#[test]
fn a_raised_error_is_drawn_at_its_line_without_its_traceback() {
    let dir = scratch("raise");
    let scene = dir.join("lick.lua");
    std::fs::write(
        &scene,
        "local x = 1\nerror(\"no pattern 'lick'; have example\")\nreturn synth.scene({})\n",
    )
    .unwrap();
    let error = script::load(&scene, 48000, None, &crate::script::config_defaults())
        .err()
        .expect("raises");
    let drawn = error_drawn(&error);
    assert!(
        drawn.starts_with("  × no pattern 'lick'; have example\n"),
        "{drawn}"
    );
    let header = format!("╭─[{}:2:1]", crate::diagnostic::path_shown(&scene));
    assert!(drawn.contains(&header), "{drawn}");
    assert!(drawn.contains("failed here"), "{drawn}");
    assert!(!drawn.contains("runtime error"), "{drawn}");
    assert!(!drawn.contains("stack traceback"), "{drawn}");
}

#[test]
fn an_error_in_a_required_file_hangs_its_caller_beneath() {
    let dir = scratch("required");
    std::fs::write(
        dir.join("helper.lua"),
        "return function()\n\terror(\"boom\")\nend\n",
    )
    .unwrap();
    let scene = dir.join("scene.lua");
    std::fs::write(
        &scene,
        "local helper = require(\"helper\")\nhelper()\nreturn synth.scene({})\n",
    )
    .unwrap();
    let error = script::load(&scene, 48000, None, &crate::script::config_defaults())
        .err()
        .expect("raises");
    let drawn = error_drawn(&error);
    assert!(drawn.starts_with("  × boom\n"), "{drawn}");
    let helper = format!(
        "╭─[{}:2:1]",
        crate::diagnostic::path_shown(&dir.join("helper.lua"))
    );
    assert!(drawn.contains(&helper), "{drawn}");
    let shown = crate::diagnostic::path_shown(&scene);
    assert!(drawn.contains(&format!("called from {shown}")), "{drawn}");
    let caller = format!("╭─[{shown}:2:1]");
    assert!(drawn.contains(&caller), "{drawn}");
}

#[test]
fn a_file_deep_in_the_home_folder_gets_its_snippet() {
    let deep = scratch("deep");
    let custom = deep.join("a-home-folder-whose-path-runs-well-past-sixty-bytes/home");
    let patterns = custom.join("pattern");
    std::fs::create_dir_all(&patterns).unwrap();
    assert!(patterns.display().to_string().len() > 60);
    std::fs::write(
        patterns.join("broken.lua"),
        "local x = 1\nerror(\"broken pattern\")\n",
    )
    .unwrap();
    let beside = scratch("deep-scene");
    let scene = beside.join("scene.lua");
    std::fs::write(
        &scene,
        "local broken = synth.pattern.broken\nreturn synth.scene({})\n",
    )
    .unwrap();
    let error = script::load(
        &scene,
        48000,
        Some(&custom),
        &crate::script::config_defaults(),
    )
    .err()
    .expect("raises");
    let drawn = error_drawn(&error);
    assert!(drawn.starts_with("  × broken pattern\n"), "{drawn}");
    assert!(drawn.contains("broken.lua:2:1]"), "{drawn}");
    assert!(drawn.contains("2 │ error(\"broken pattern\")"), "{drawn}");
    assert!(drawn.contains("scene.lua:1:1]"), "{drawn}");
}

#[test]
fn a_missing_stock_file_is_drawn_with_its_restore_line() {
    let home = scratch("stock-missing");
    script::home::ready(&home).unwrap();
    std::fs::remove_file(home.join("wave/sine.lua")).unwrap();
    let scene = home.join("scene.lua");
    std::fs::write(
        &scene,
        "local sine = require(\"wave.sine\")\nreturn synth.scene({})\n",
    )
    .unwrap();
    let error = script::load(
        &scene,
        48000,
        Some(&home),
        &crate::script::config_defaults(),
    )
    .err()
    .expect("raises");
    assert!(matches!(error.kind(), ErrorKind::StockMissing { .. }));
    let drawn = error_drawn(&error);
    assert!(drawn.contains("scene.lua:1:1]"), "{drawn}");
    assert!(
        drawn.contains(&format!("help: {}", error.kind().help()[0])),
        "{drawn}"
    );
}

#[test]
fn a_missing_value_is_labelled_where_it_is_used() {
    let home = scratch("value-missing");
    script::home::ready(&home).unwrap();
    std::fs::remove_file(home.join("wave/saw.lua")).unwrap();
    let scene = home.join("scene.lua");
    std::fs::write(
        &scene,
        "local saw = synth.wave.saw\nreturn synth.scene({})\n",
    )
    .unwrap();
    let error = script::load(
        &scene,
        48000,
        Some(&home),
        &crate::script::config_defaults(),
    )
    .err()
    .expect("raises");
    let drawn = error_drawn(&error);
    assert!(drawn.contains("used here"), "{drawn}");
    assert!(!drawn.contains("made here"), "{drawn}");
}

#[test]
fn a_fold_lists_each_item_then_its_commands() {
    let ds = [
        Diagnostic::fallback("wave/square.lua"),
        Diagnostic::fallback("wave/saw.lua"),
    ];
    let drawn = draw(&ds, false);
    let square = drawn.find("· wave/square.lua").expect(&drawn);
    let saw = drawn.find("· wave/saw.lua").expect(&drawn);
    let sync = drawn
        .find(&format!("help: {}\n", crate::script::SYNC))
        .expect(&drawn);
    assert!(square < saw && saw < sync, "{drawn}");
    assert_eq!(drawn.matches("help:").count(), 1, "{drawn}");
    assert_eq!(drawn.matches('⚠').count(), 1, "{drawn}");
}

#[test]
fn several_diagnostics_close_with_a_count() {
    let ds = [
        Diagnostic::fallback("wave/square.lua"),
        Diagnostic::from(Cli::TokenRejected),
    ];
    assert_eq!(closing(&ds, 1), Some((0, 2)));
    assert_eq!(closing(&ds[..1], 1), None);
}

#[test]
fn one_diagnostic_from_several_files_closes_with_a_count() {
    let ds = [Diagnostic::fallback("wave/square.lua")];
    assert_eq!(closing(&ds, 14), Some((0, 1)));
}

#[test]
fn warnings_at_one_line_share_one_snippet() {
    let dir = scratch("shared");
    let file = dir.join("scene.lua");
    std::fs::write(&file, "local osc = synth.osc({ waveforms = { w } })\n").unwrap();
    let at = || Some(format!("{}:1", file.display()));
    let seam = warning(
        DiagnosticKind::Seam {
            wave: None,
            seam: 0.5,
        },
        at(),
    );
    let dc = warning(
        DiagnosticKind::DcOffset {
            wave: None,
            dc: 0.25,
        },
        at(),
    );
    let drawn = draw(&[seam.clone(), dc.clone()], false);
    assert!(drawn.starts_with("  ⚠"), "{drawn}");
    assert_eq!(drawn.matches("╭─[").count(), 1, "{drawn}");
    assert!(drawn.contains(&format!("⚠ {}", seam.message)), "{drawn}");
    assert!(drawn.contains(&format!("⚠ {}", dc.message)), "{drawn}");
}

#[test]
fn items_under_a_snippet_carry_their_level() {
    let dir = scratch("levels");
    let file = dir.join("scene.lua");
    std::fs::write(&file, "local osc = synth.osc({ waveforms = { w } })\n").unwrap();
    let at = || Some(format!("{}:1", file.display()));
    let seam = warning(
        DiagnosticKind::Seam {
            wave: None,
            seam: 0.5,
        },
        at(),
    );
    let worse = Diagnostic {
        severity: Severity::Error,
        ..warning(
            DiagnosticKind::DcOffset {
                wave: None,
                dc: 0.25,
            },
            at(),
        )
    };
    let drawn = draw(&[seam.clone(), worse.clone()], false);
    assert!(drawn.contains(&format!("⚠ {}", seam.message)), "{drawn}");
    assert!(drawn.contains(&format!("× {}", worse.message)), "{drawn}");
    assert!(!drawn.contains(&format!("· {}", seam.message)), "{drawn}");
    assert!(drawn.starts_with("  ×"), "the head is the worst: {drawn}");
}

#[test]
fn an_item_under_a_snippet_drops_what_it_is_about() {
    let dir = scratch("about");
    let file = dir.join("scene.lua");
    std::fs::write(&file, "local osc = synth.osc({ waveforms = { w } })\n").unwrap();
    let mut seam = spec::Diagnostic::new(DiagnosticKind::Seam {
        wave: None,
        seam: 0.5,
    });
    seam.at = Some(format!("{}:1", file.display()));
    let about = format!("{}:1", file.display());
    let d = Diagnostic::warning(&seam, Some(&about));
    let drawn = draw(&[d.clone(), d.clone()], false);
    assert!(drawn.contains(&format!("⚠ {}", d.message)), "{drawn}");
    assert!(!drawn.contains(&format!("⚠ {about}")), "{drawn}");
}

#[test]
fn a_warning_with_no_field_labels_its_constructor_call() {
    let dir = scratch("call");
    let file = dir.join("scene.lua");
    let line = "\tinput = { synth.input.keyboard() },";
    std::fs::write(&file, format!("return synth.scene({{\n{line}\n}})\n")).unwrap();
    let d = warning(
        DiagnosticKind::KeyboardUnconnected,
        Some(format!("{}:2", file.display())),
    );
    let name = file.display().to_string();
    let (_, labels) = super::source::snippet(&name, &name, &d.related).unwrap();
    let start = "return synth.scene({\n".len() + line.find("synth.input").unwrap();
    assert_eq!(labels[0].offset(), start);
    assert_eq!(labels[0].len(), "synth.input.keyboard()".len());
}

#[test]
fn members_at_one_line_keep_what_each_is_about() {
    let dir = scratch("owners");
    let file = dir.join("scene.lua");
    std::fs::write(&file, "local osc = synth.osc({ waveforms = { w } })\n").unwrap();
    let mut seam = spec::Diagnostic::new(DiagnosticKind::Seam {
        wave: None,
        seam: 0.5,
    });
    seam.at = Some(format!("{}:1", file.display()));
    let lead = Diagnostic::warning(&seam, Some("lead"));
    let pad = Diagnostic::warning(&seam, Some("pad"));
    let drawn = draw(&[lead.clone(), pad.clone()], false);
    for d in [&lead, &pad] {
        let about = d.about.as_deref().unwrap();
        assert!(
            drawn.contains(&format!("⚠ {about}: {}", d.message)),
            "{drawn}"
        );
    }
}
