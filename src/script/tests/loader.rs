use super::*;

#[test]
fn a_scene_requires_modules_beside_it() {
    load(&fixture("beside"), 48000, None, &settings()).unwrap();
}

#[test]
fn a_scene_requires_from_the_home_folder() {
    let custom = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/lua/loader/home");
    load(&fixture("from_home"), 48000, Some(&custom), &settings()).unwrap();
}

#[test]
fn a_file_beside_the_scene_never_replaces_the_language() {
    load(&fixture("no_shadow"), 48000, None, &settings()).unwrap();
}

/// A home folder with every stock file but `deleted`.
fn home_without(test: &str, deleted: &str) -> TempDir {
    let home = TempDir::new(test);
    home::ready(&home).unwrap();
    std::fs::remove_file(home.join(deleted)).unwrap();
    home
}

/// The error loading `source` as `scene.lua` in `home`.
fn missing(home: &TempDir, source: &str) -> Error {
    let scene = home.join("scene.lua");
    std::fs::write(&scene, source).unwrap();
    load(&scene, 48000, Some(home), &settings())
        .err()
        .expect("a stock file is missing")
}

/// Loads `source` as `scene.lua` in `home`.
fn load_home(home: &TempDir, source: &str) -> Result<Scene, Error> {
    let scene = home.join("scene.lua");
    std::fs::write(&scene, source).unwrap();
    load(&scene, 48000, Some(home), &settings())
}

#[test]
fn a_default_with_its_stock_file_missing_uses_the_built_in_copy() {
    let home = home_without("fallback-slope", "slope/linear.lua");
    let scene = load_home(
        &home,
        "local lead = daw.instrument({ envelope = daw.envelope({}) })\n\
         return daw.scene({ play = { daw.sequence({ steps = { lead:note(60) } }) } })",
    )
    .unwrap();
    assert_eq!(scene.fallbacks, ["slope/linear.lua"]);
}

#[test]
fn a_default_uses_its_stock_file_when_present() {
    let home = TempDir::new("default-present");
    home::ready(&home).unwrap();
    std::fs::write(home.join("wave/square.lua"), "error('edited square')").unwrap();
    let loaded = load_home(
        &home,
        "local lead = daw.instrument({})\n\
         return daw.scene({ play = { daw.sequence({ steps = { lead:note(60) } }) } })",
    );
    let error = loaded.err().expect("the edited file runs");
    assert!(
        matches!(error.kind(), ErrorKind::Runtime { message, .. } if message == "edited square"),
        "{error:?}"
    );
}

#[test]
fn a_missing_stock_file_used_by_name_fails_after_a_default_fell_back() {
    let home = home_without("fallback-then-name", "slope/linear.lua");
    let error = missing(
        &home,
        "daw.envelope({})\nlocal linear = daw.slope.linear\nreturn daw.scene({})",
    );
    let help = error.kind().help();
    assert!(help[0].starts_with(crate::script::SYNC), "{help:?}");
    assert_eq!(help.len(), 2, "and what the folder has: {help:?}");
    assert_eq!(error.at().and_then(|at| at.line), Some(2));
}

#[test]
fn a_deleted_module_names_the_require_that_needed_it() {
    let home = home_without("missing-require", "wave/saw.lua");
    let error = missing(
        &home,
        "local saw = require(\"wave.saw\")\nreturn daw.scene({})",
    );
    assert!(
        matches!(error.kind(), ErrorKind::StockMissing { file, why }
            if file == "wave/saw.lua" && why == "needed by require(\"wave.saw\")"),
        "{error}"
    );
    assert_eq!(error.at().and_then(|at| at.line), Some(1));
}

#[test]
fn a_folder_file_is_a_value_by_its_path() {
    let home = TempDir::new("by-path");
    home::ready(&home).unwrap();
    std::fs::write(
        home.join("instrument/bass.lua"),
        "return daw.instrument({ voice_count = 2 })",
    )
    .unwrap();
    let scene = home.join("scene.lua");
    std::fs::write(
        &scene,
        "local bass = daw.instrument.bass\n\
         assert(rawequal(bass, daw.instrument.bass), 'run once')\n\
         assert(rawequal(bass, require('instrument.bass')), 'one module')\n\
         return daw.scene({ play = { daw.sequence({ steps = { bass:note(40) } }) } })",
    )
    .unwrap();
    let scene = load(&scene, 48000, Some(&home), &settings()).unwrap();
    assert_eq!(scene.reports[0].0, "bass");
}

#[test]
fn an_unknown_name_lists_the_files_there_are() {
    let home = TempDir::new("unknown-name");
    home::ready(&home).unwrap();
    std::fs::write(
        home.join("instrument/bass.lua"),
        "return daw.instrument({})",
    )
    .unwrap();
    let error = missing(
        &home,
        "local bas = daw.instrument.bas\nreturn daw.scene({})",
    );
    assert!(
        matches!(error.kind(), ErrorKind::NoFile { kind, name, have, stock: None }
            if kind == "instrument" && name == "bas"
                && *have == ["bass", "lead", "morph", "sweep"]),
        "{:?}",
        error.kind()
    );
    // what the folder has
    assert_eq!(error.kind().help().len(), 1);
    assert_eq!(error.at().and_then(|at| at.line), Some(1));
}

#[test]
fn a_file_a_builder_hides_fails_naming_it() {
    let home = TempDir::new("shadowed");
    home::ready(&home).unwrap();
    std::fs::write(home.join("temperament/equal.lua"), "return {}").unwrap();
    let error = missing(&home, "return daw.scene({})");
    assert!(
        matches!(error.kind(), ErrorKind::ShadowedFile { file, value, name }
            if file == "temperament/equal.lua" && value == "temperament" && name == "equal"),
        "{:?}",
        error.kind()
    );
}

#[test]
fn a_builder_is_callable_and_reads_its_folder() {
    let source = case("a_builder_is_callable_and_reads_its_folder");
    load_source(&source, "test", 48000).unwrap();
}

#[test]
fn a_deleted_stock_value_says_how_to_restore_it() {
    let home = home_without("missing-value", "wave/saw.lua");
    let error = missing(&home, "local saw = daw.wave.saw\nreturn daw.scene({})");
    assert!(
        matches!(error.kind(), ErrorKind::NoFile { kind, name, have, stock: Some(stock), .. }
            if kind == "wave" && name == "saw" && *have == ["sine", "square", "triangle"]
                && stock == "wave/saw.lua"),
        "{:?}",
        error.kind()
    );
}

#[test]
fn without_a_home_folder_the_values_are_the_stock_files() {
    let source = "local saw = daw.wave.saw\n\
                  assert(type(saw) == 'function')\n\
                  return daw.scene({ tuning = daw.tuning.just_a440 })";
    load_source(source, "test", 48000).unwrap();
    let error = load_source("return daw.instrument.bass", "test", 48000)
        .err()
        .expect("no bass in stock");
    assert!(
        matches!(error.kind(), ErrorKind::NoFile { kind, name, have, .. }
            if kind == "instrument" && name == "bass" && *have == ["lead", "morph", "sweep"]),
        "{:?}",
        error.kind()
    );
}

#[test]
fn a_scene_with_no_keyboard_gets_its_control_keys_without_qwerty() {
    let home = home_without("missing-qwerty", "keyboard/qwerty.lua");
    let scene = load_home(&home, "return daw.scene({})").unwrap();
    assert_eq!(scene.fallbacks, ["keyboard/qwerty.lua"]);
}

#[test]
fn a_deleted_file_that_is_not_stock_lists_the_paths_tried() {
    let home = TempDir::new("missing-own");
    home::ready(&home).unwrap();
    let error = missing(&home, "return require(\"helpers.chords\")");
    let looked = home.join("helpers").join("chords.lua");
    assert!(
        matches!(error.kind(), ErrorKind::NoModule { name, tried, .. }
            if name == "helpers.chords" && tried.contains(&looked)),
        "{:?}",
        error.kind()
    );
}

#[test]
fn a_missing_module_lists_only_the_scene_folder() {
    let song = fixture("missing");
    let error = load(&song, 48000, None, &settings())
        .err()
        .expect("nowhere.lua");
    // neither the cwd nor the system's Lua folders are searched
    let folder = song.parent().unwrap();
    assert!(
        matches!(error.kind(), ErrorKind::NoModule { tried, .. }
            if tried.first() == Some(&song.with_file_name("nowhere.lua"))
                && tried.iter().all(|path| path.starts_with(folder))),
        "{:?}",
        error.kind()
    );
}

#[test]
fn a_module_name_cannot_leave_its_folder() {
    for name in ["..secret", "a..b", "a/b", ""] {
        let error = load_source(&format!("return require('{name}')"), "test", 48000)
            .err()
            .expect(name);
        assert!(
            matches!(error.kind(), ErrorKind::ModuleName { name: got } if got == name),
            "{name}: {:?}",
            error.kind()
        );
    }
}

#[test]
fn the_language_is_never_read_from_the_home_folder() {
    let custom = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/lua/loader/home");
    let error = load(
        &fixture("no_home_require"),
        48000,
        Some(&custom),
        &settings(),
    )
    .err()
    .expect("daw/extra.lua is not a module");
    assert!(
        matches!(error.kind(), ErrorKind::NoBuiltIn { name } if name == "daw.extra"),
        "{:?}",
        error.kind()
    );
}

#[test]
fn a_scene_with_no_tuning_uses_the_stock_tuning_file() {
    let home = TempDir::new("tuning-default");
    home::ready(&home).unwrap();
    std::fs::write(
        home.join("tuning/equal_a440.lua"),
        "return daw.tuning({ temperament = daw.temperament.equal_12, reference = { note = 69, hz = 432 } })",
    )
    .unwrap();
    let scene = load_home(&home, "return daw.scene({})").unwrap();
    assert_eq!(scene.freqs.hz(69), Some(432.0));
}

#[test]
fn the_default_tuning_loads_without_its_temperament_file() {
    let home = home_without("temperament-missing", "temperament/equal_12.lua");
    let scene = load_home(&home, "return daw.scene({})").unwrap();
    assert_eq!(scene.freqs.hz(69), Some(440.0));
    assert_eq!(scene.fallbacks, ["temperament/equal_12.lua"]);
}

#[test]
fn a_scene_with_no_tuning_falls_back_when_its_file_is_missing() {
    let home = home_without("tuning-missing", "tuning/equal_a440.lua");
    let scene = load_home(&home, "return daw.scene({})").unwrap();
    assert_eq!(scene.freqs.hz(69), Some(440.0));
    assert_eq!(scene.fallbacks, ["tuning/equal_a440.lua"]);
}

#[test]
fn an_envelope_fills_missing_fields_from_the_stock_default() {
    let home = TempDir::new("envelope-gate");
    home::ready(&home).unwrap();
    std::fs::write(
        home.join("envelope/gate.lua"),
        "return daw.envelope({ attack = 7, decay = 3, sustain = 0.5, release = 250 })",
    )
    .unwrap();
    load_home(
        &home,
        "local some = daw.envelope({ attack = 5 })\n\
         assert(some.attack == 5 and some.decay == 3 and some.release == 250)\n\
         assert(some.decay_curve == daw.slope.linear)\n\
         local lead = daw.instrument({})\n\
         assert(lead.envelope.attack == 7 and lead.envelope.sustain == 0.5)\n\
         assert(not rawequal(lead.envelope, daw.envelope.gate))\n\
         return daw.scene({})",
    )
    .unwrap();
}

#[test]
fn a_default_envelope_missing_a_field_names_it_instead_of_looping() {
    let home = TempDir::new("envelope-gate-partial");
    home::ready(&home).unwrap();
    std::fs::write(
        home.join("envelope/gate.lua"),
        "return daw.envelope({ attack = 1, decay = 0, sustain = 1 })",
    )
    .unwrap();
    for source in [
        "local lead = daw.instrument({})",
        "local env = daw.envelope.gate",
        "local env = daw.envelope({ attack = 2 })",
    ] {
        let error = load_home(
            &home,
            &format!(
                "{source}\nreturn daw.scene({{ play = {{ daw.sequence({{ \
                 steps = {{ daw.instrument({{}}):note(60) }} }}) }} }})"
            ),
        )
        .err()
        .expect(source);
        assert!(
            matches!(error.kind(), ErrorKind::MissingField),
            "{source}: {error:?}"
        );
        assert_eq!(
            error.path().last(),
            Some(&PathSegment::Field("release".to_string())),
            "{source}"
        );
    }
}

#[test]
fn a_default_envelope_and_its_curve_both_missing_fall_back_and_stay_named() {
    let home = home_without("envelope-and-slope-missing", "envelope/gate.lua");
    std::fs::remove_file(home.join("slope/linear.lua")).unwrap();
    let scene = load_home(
        &home,
        "local lead = daw.instrument({})\n\
         return daw.scene({ play = { daw.sequence({ steps = { lead:note(60) } }) } })",
    )
    .unwrap();
    assert_eq!(scene.fallbacks, ["slope/linear.lua", "envelope/gate.lua"]);
    let error = missing(
        &home,
        "daw.instrument({})\nlocal env = daw.envelope.gate\nreturn daw.scene({})",
    );
    assert_eq!(error.at().and_then(|at| at.line), Some(2));
}
