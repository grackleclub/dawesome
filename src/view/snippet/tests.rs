use super::*;
use crate::script::tests::TempDir;

#[test]
fn a_span_covers_one_line_without_its_ending() {
    let text = "first\r\nsecond\nthird";
    assert_eq!(span(text, 1), Some((0, 5)));
    assert_eq!(span(text, 2), Some((7, 6)));
    assert_eq!(span(text, 3), Some((14, 5)));
    assert_eq!(span(text, 4), None);
}

#[test]
fn a_warning_is_drawn_under_the_line_it_names() {
    let dir = scratch("warning");
    let file = dir.join("scene.lua");
    std::fs::write(&file, "local a = 1\nlocal pad = synth.instrument({})\n").unwrap();
    let mut warning = spec::Diagnostic::new(spec::DiagnosticKind::ReleaseZero);
    warning.at = Some(format!("{}:2", file.display()));
    let drawn = diagnostic(&warning, Some("pad"), false);
    assert!(drawn.contains(&format!("pad: {}", warning.kind)), "{drawn}");
    assert!(drawn.contains("scene.lua:2:1]"), "{drawn}");
    assert!(drawn.contains("2 │ local pad"), "{drawn}");
    assert!(drawn.contains("made here"), "{drawn}");
}

#[test]
fn a_warning_from_an_unread_file_is_drawn_without_a_snippet() {
    let mut warning = spec::Diagnostic::new(spec::DiagnosticKind::ReleaseZero);
    warning.at = Some("no-such-scene.lua:2".to_string());
    let drawn = diagnostic(&warning, None, false);
    let line = format!("no-such-scene.lua:2: {}", warning.kind);
    assert!(drawn.contains(&line), "{drawn}");
    assert!(!drawn.contains("made here"), "{drawn}");
}

#[test]
fn a_logged_warning_shows_its_fields_where_it_was_logged() {
    let dir = scratch("log");
    let file = dir.join("scene.lua");
    std::fs::write(&file, "synth.log.warn(\"bright\", { hz = 800 })\n").unwrap();
    let mut warning = spec::Diagnostic::new(spec::DiagnosticKind::Log {
        severity: Severity::Warn,
        message: "bright".to_string(),
    });
    warning.at = Some(format!("{}:1", file.display()));
    warning.fields = vec![("hz".to_string(), serde_json::json!(800))];
    let drawn = diagnostic(&warning, None, false);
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
    let drawn = error_drawn(&error, false);
    assert!(
        drawn.contains("instrument `lead`: envelope.sustain is 2"),
        "{drawn}"
    );
    assert!(drawn.contains("scene.lua:1:1]"), "{drawn}");
    assert!(drawn.contains("envelope made here"), "{drawn}");
    assert!(drawn.contains("lead.lua:2:1]"), "{drawn}");
    assert!(drawn.contains("`lead` made here"), "{drawn}");
    assert!(drawn.contains("`lead` is made in"), "{drawn}");
    assert!(!drawn.contains("Advice:"), "{drawn}");
}

/// A scratch folder outside the working one, so files show relative to it.
fn scratch(name: &str) -> TempDir {
    TempDir::new(&format!("snippet-{name}"))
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
    let drawn = error_drawn(&error, false);
    assert!(
        drawn.starts_with("  × no pattern 'lick'; have example\n"),
        "{drawn}"
    );
    assert!(drawn.contains("╭─[lick.lua:2:1]"), "{drawn}");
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
    let drawn = error_drawn(&error, false);
    assert!(drawn.starts_with("  × boom\n"), "{drawn}");
    assert!(drawn.contains("╭─[helper.lua:2:1]"), "{drawn}");
    assert!(drawn.contains("called from scene.lua"), "{drawn}");
    assert!(drawn.contains("╭─[scene.lua:2:1]"), "{drawn}");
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
    let at = error.at().expect("placed");
    assert_eq!(at.file, patterns.join("broken.lua").display().to_string());
    let drawn = error_drawn(&error, false);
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
    let drawn = error_drawn(&error, false);
    assert!(
        drawn.starts_with("  × wave/sine.lua is missing: needed by require(\"wave.sine\")\n"),
        "{drawn}"
    );
    assert!(drawn.contains("scene.lua:1:1]"), "{drawn}");
    assert!(
        drawn.contains("ℹ it's a stock file; restore it: synth edit --restore wave/sine"),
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
    let drawn = error_drawn(&error, false);
    assert!(
        drawn.starts_with("  × no wave 'saw' in wave/; have sine, square, triangle\n"),
        "{drawn}"
    );
    assert!(drawn.contains("used here"), "{drawn}");
    assert!(!drawn.contains("made here"), "{drawn}");
    assert!(
        drawn.contains("ℹ it's a stock file; restore it: synth edit --restore wave/saw"),
        "{drawn}"
    );
}
