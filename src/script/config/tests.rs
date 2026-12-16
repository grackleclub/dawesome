use super::*;
use crate::script::tests::{matches_debug, TempDir};

/// `path`, a Unix-style absolute path, made absolute on the test host:
/// Windows needs a drive, so `/h` becomes `C:/h` there.
fn abs(path: &str) -> PathBuf {
    match cfg!(windows) {
        true => PathBuf::from(format!("C:{path}")),
        false => PathBuf::from(path),
    }
}

/// An environment value: absolute ones go through [`abs`], relative
/// ones are passed as written.
fn var(value: &str) -> OsString {
    match value.starts_with('/') {
        true => abs(value).into_os_string(),
        false => OsString::from(value),
    }
}

/// A Unix environment with these XDG and HOME values.
fn unix(xdg: Option<&str>, home: Option<&str>) -> Dirs {
    Dirs {
        synth_home: None,
        xdg_config: xdg.map(var),
        xdg_data: xdg.map(var),
        xdg_state: xdg.map(var),
        home: home.map(var),
        appdata: None,
        userprofile: None,
        windows: false,
    }
}

/// A Windows environment with these APPDATA and USERPROFILE values.
fn windows(appdata: Option<&str>, userprofile: Option<&str>) -> Dirs {
    Dirs {
        synth_home: None,
        xdg_config: None,
        xdg_data: None,
        xdg_state: None,
        home: None,
        appdata: appdata.map(var),
        userprofile: userprofile.map(var),
        windows: true,
    }
}

fn at(xdg: Option<&str>, home: Option<&str>) -> Option<PathBuf> {
    let custom = unix(xdg, home).custom().unwrap();
    custom.map(|dir| dir.join(SETTINGS))
}

#[test]
fn the_path_prefers_xdg() {
    assert_eq!(
        at(Some("/x"), Some("/h")),
        Some(abs("/x/synth/settings.lua"))
    );
    assert_eq!(
        at(None, Some("/h")),
        Some(abs("/h/.local/share/synth/settings.lua"))
    );
}

#[test]
fn the_path_ignores_relative_dirs() {
    assert_eq!(
        at(Some("x"), Some("/h")),
        Some(abs("/h/.local/share/synth/settings.lua"))
    );
    assert_eq!(at(None, Some("h")), None);
    assert_eq!(at(None, None), None);
}

#[test]
fn the_log_prefers_xdg_state() {
    let log = |xdg, home| unix(xdg, home).state().map(|dir| under(dir, &LOG));
    assert_eq!(log(Some("/x"), Some("/h")), Some(abs("/x/synth/log.jsonl")));
    assert_eq!(
        log(None, Some("/h")),
        Some(abs("/h/.local/state/synth/log.jsonl"))
    );
    assert_eq!(log(Some("x"), None), None);
}

fn user(source: &str) -> Result<Config, Error> {
    resolve(Some((source, "test")))
}

#[test]
fn a_missing_file_reads_as_none() {
    assert_eq!(
        read(Path::new("/nonexistent/synth/settings.lua")).unwrap(),
        None
    );
}

#[test]
fn a_config_runs_in_the_sandbox() {
    let config = resolve(Some((
        "return { queue = rawget(_G, 'os') and 32 or 64 }",
        "test",
    )))
    .unwrap();
    assert_eq!(config.queue, 64);
}

#[test]
fn the_defaults_are_the_built_in_file() {
    let config = resolve(None).unwrap();
    assert_eq!(config.buffer.size, None);
    assert_eq!(config.buffer.next(256), Some(512));
    assert_eq!(config.queue, 256);
    assert_eq!(config.tui.poll, Duration::from_millis(16));
    assert_eq!(config.tui.meter_hold, Duration::from_millis(560));
    assert_eq!(config.tui.meter_fall, Duration::from_millis(280));
    assert_eq!(config.tui.meter_floor_db, -60.0);
    assert_eq!(config.tui.latency_window, Duration::from_secs(5));
    assert_eq!(config.tui.latency_records, 1024);
    assert_eq!(config.tui.faults, 64);
    assert_eq!(config.input.audio.channel, 0);
    assert_eq!(config.tui.source_stream, StreamName::OutputAudio);
    assert_eq!(config.tui.source_channel, 0);
    assert_eq!(config.tui.source_tee, Duration::from_millis(100));
    assert_eq!(config.tui.scope_history, Duration::from_millis(250));
    assert_eq!(config.tui.scope_cycles, 2.0);
    assert_eq!(config.tui.spectrum_size, 4096);
    assert_eq!(config.tui.spectrum_floor_db, -60.0);
    assert_eq!(config.tui.spectrum_height, 50.0);
    assert_eq!(config.tui.log_rows, 4);
    assert_eq!(config.tui.log_queue, 256);
    assert_eq!(config.tui.log_history, 1000);
    assert_eq!(config.log.level, crate::spec::Severity::Debug);
    assert_eq!(config.log.age_hours, 24);
    assert_eq!(config.log.size_kb, 1024);
    assert!(!config.log.strict);
    assert_eq!(config.tui.latency_floor_ms, 0.01);
    assert_eq!(config.tui.latency_ceil_ms, 100.0);
    let budget = |warn, danger| Budget { warn, danger };
    assert_eq!(config.tui.input_budget, budget(1.0, 5.0));
    assert_eq!(config.tui.midi_budget, budget(1.0, 5.0));
    assert_eq!(config.tui.render_budget, budget(5.0, 10.0));
    assert_eq!(config.tui.output_budget, budget(10.0, 20.0));
    assert_eq!(config.tui.total_budget, budget(10.0, 20.0));
    assert_eq!(config.tui.fps, budget(30.0, 24.0));
}

#[test]
fn an_empty_file_is_the_defaults() {
    assert_eq!(user("return {}").unwrap(), resolve(None).unwrap());
}

/// The built-in `version`.
fn built_in() -> semver::Version {
    let lua = lua().unwrap();
    version(&super::built_in(&lua).unwrap(), "test")
        .unwrap()
        .expect("the options list names a version")
}

#[test]
fn versions_parse_and_order_as_semver() {
    let parsed = |text: &str| {
        let lua = lua().unwrap();
        let table = lua.create_table().unwrap();
        table.set(field::VERSION, text).unwrap();
        version(&table, "test").ok().flatten()
    };
    let v = |text| parsed(text).unwrap_or_else(|| panic!("{text}"));
    assert!(v("0.17.1") < v("0.18.0-beta.1"));
    assert!(v("0.18.0-beta.1") < v("0.18.0-beta.2"));
    assert!(v("0.18.0-beta.2") < v("0.18.0"));
    assert!(v("0.9.0") < v("0.10.0"));
    assert_eq!(v("1.2.3-beta.4").to_string(), "1.2.3-beta.4");
    for bad in [
        "",
        "1.2",
        "1.2.3.4",
        "01.2.3",
        "1.2.x",
        "1.2.3-rc.1",
        "1.2.3-beta",
        "1.2.3+beef3d0",
        "v1.2.3",
    ] {
        assert_eq!(parsed(bad), None, "{bad}");
    }
}

#[test]
fn a_file_without_a_version_is_out_of_date() {
    assert!(outdated_in("return {}", "test").unwrap());
}

#[test]
fn a_file_older_than_the_built_in_is_out_of_date() {
    assert!(outdated_in("return { version = '0.0.1' }", "test").unwrap());
}

#[test]
fn a_file_as_new_is_current_and_loads() {
    let current = format!("return {{ version = '{}' }}", built_in());
    assert!(!outdated_in(&current, "test").unwrap());
    let running = format!("return {{ version = '{}' }}", env!("CARGO_PKG_VERSION"));
    assert_eq!(user(&running).unwrap(), resolve(None).unwrap());
}

/// A file from a release after this one, with a field this one rejects.
const NEWER: &str = "return { version = '999.0.0', tui = { pol = 16 } }";

#[test]
fn a_file_from_a_newer_synth_fails_before_its_fields_are_checked() {
    let newer = |error: Error| {
        matches!(error.kind(), ErrorKind::ConfigNewer { file, running }
            if file == "999.0.0" && running == env!("CARGO_PKG_VERSION"))
    };
    assert!(newer(user(NEWER).unwrap_err()));
    assert!(newer(outdated_in(NEWER, "test").unwrap_err()));
}

#[test]
fn a_file_from_a_newer_synth_is_not_rebuilt() {
    assert!(matches!(
        rebuild(NEWER, "test").as_ref().map_err(Error::kind),
        Err(ErrorKind::ConfigNewer { .. })
    ));
}

#[test]
fn an_older_file_still_migrates() {
    let old = "return { version = '0.20.0', tui = { source = { stream = 'output' } } }";
    assert_eq!(
        user(old).unwrap().tui.source_stream,
        StreamName::OutputAudio
    );
}

#[test]
fn trim_size_kb_moves_to_log_size() {
    let old = "return { version = '0.25.0', log = { trim_size_kb = 512 } }";
    assert_eq!(user(old).unwrap().log.size_kb, 512);
}

#[test]
fn a_log_level_is_a_constant_known_by_identity() {
    let config = user(&current("log = { level = synth.log.level.error }")).unwrap();
    assert_eq!(config.log.level, crate::spec::Severity::Error);
    let error = user(&current("log = { level = 'debug' }")).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::UnknownLevel { level, .. } if level == "\"debug\""),
        "{:?}",
        error.kind()
    );
}

#[test]
fn a_bad_version_is_named() {
    let error = user("return { version = '1.2' }").unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::ConfigVersion { name, version } if name == "test" && version == "1.2"),
        "{error}"
    );
    let error = inner(user("return { version = 1 }").unwrap_err());
    assert!(
        matches!(
            error.kind(),
            ErrorKind::WrongType {
                expected: "a string",
                ..
            }
        ),
        "{:?}",
        error.kind()
    );
    assert_eq!(fields(&error), ["version"]);
}

fn rebuilt(source: &str) -> String {
    rebuild(source, "test")
        .and_then(|rebuilt| rebuilt.text)
        .unwrap_or_else(|e| panic!("{source}: {e:#}"))
}

#[test]
fn an_empty_file_rebuilds_as_the_template() {
    assert_eq!(rebuilt("return {}"), template().unwrap());
}

#[test]
fn a_rebuilt_file_loads_as_the_user_file_did() {
    for source in [
        "return { queue = 512 }",
        "return { version = '0.0.1', buffer = { size = 128 } }",
        "return { tui = { meter_floor = -90, poll = 8.5 } }",
        "return { tui = { meter_latency = { render = { warn = 6 }, ceil = 50 } } }",
        "return { tui = { meter_fps = { danger = 12 } } }",
        "return { tui = { source = { channel = 2 }, spectrum = { size = 8192 } } }",
        "return { log = { level = synth.log.level.warn, size = 0, strict = true } }",
        // needs all 17 digits to read back the same
        "return { tui = { scope = { cycles = 1 / 3 } } }",
        "return { editor = 'code --wait' }",
        "return { editor = '~/a\\nb\\t\\\\c' }",
        "local floor = -48 return { tui = { meter_floor = floor, spectrum = { floor = floor * 2 } } }",
    ] {
        let rebuilt = rebuilt(source);
        assert!(!outdated_in(&rebuilt, "test").unwrap(), "{rebuilt}");
        assert_eq!(
            user(&rebuilt).unwrap(),
            user(source).unwrap(),
            "{source}\n{rebuilt}"
        );
    }
}

#[test]
fn a_rebuilt_file_writes_values_in_place() {
    let rebuilt = rebuilt(
        "-- mine\nreturn { queue = 512, tui = { meter_latency = { render = { warn = 6 } } } }",
    );
    assert!(!rebuilt.contains("-- mine"), "{rebuilt}");
    assert!(
        rebuilt.contains("\tqueue = 512, -- events queued"),
        "{rebuilt}"
    );
    assert!(
        rebuilt.contains(
            "\t\t\trender = { -- ms, pushed until the callback applied it\n\
             \t\t\t\twarn = 6, -- where a reading turns yellow\n\
             \t\t\t\t-- danger = 10, -- where it turns red\n\
             \t\t\t},"
        ),
        "{rebuilt}"
    );
    assert!(
        rebuilt.contains("\t\t-- size = 0, -- frames per callback"),
        "{rebuilt}"
    );
    assert!(
        rebuilt.contains(&format!("\tversion = \"{}\",", built_in())),
        "{rebuilt}"
    );
}

#[test]
fn a_rebuilt_editor_is_uncommented() {
    let rebuilt = rebuilt("return { editor = 'my \"editor\"' }");
    assert!(
        rebuilt.contains("\teditor = \"my \\\"editor\\\"\", -- editor after"),
        "{rebuilt}"
    );
    assert!(!rebuilt.contains("-- editor ="), "{rebuilt}");
}

#[test]
fn an_editor_is_split_on_whitespace() {
    assert!(resolve(None).unwrap().editor.is_empty());
    let config = user("return { editor = ' code  --wait ' }").unwrap();
    assert_eq!(config.editor, ["code", "--wait"]);
}

#[test]
fn the_template_loads_as_the_defaults() {
    let template = template().unwrap();
    assert_eq!(user(&template).unwrap(), resolve(None).unwrap());
    assert!(!outdated_in(&template, "test").unwrap());
}

#[test]
fn a_value_with_no_option_is_not_written() {
    let lua = lua().unwrap();
    let set = write::values(&lua, &lua.create_table().unwrap(), "test").unwrap();
    assert!(set.is_empty());
    let unknown = lua.load("return { tui = { pol = 16 } }").eval().unwrap();
    let set = write::values(&lua, &unknown, "test").unwrap();
    assert!(write::write(&lua, set, "test").is_err());
}

#[test]
fn a_file_that_does_not_load_is_not_rebuilt() {
    assert!(rebuild("return { queue = 8 }", "test")
        .and_then(|rebuilt| rebuilt.text)
        .is_err());
}

#[test]
fn a_file_changes_only_what_it_sets() {
    let config = user("return { queue = 512, tui = { meter_floor = -90 } }").unwrap();
    let defaults = resolve(None).unwrap();

    assert_eq!(config.queue, 512);
    assert_eq!(config.tui.meter_floor_db, -90.0);
    // the rest of `tui` is merged, not replaced
    assert_eq!(config.tui.poll, defaults.tui.poll);
    assert_eq!(config.tui.meter_hold, defaults.tui.meter_hold);
    assert_eq!(config.buffer, defaults.buffer);
}

#[test]
fn a_nested_budget_changes_only_what_it_sets() {
    let config = user("return { tui = { meter_latency = { render = { warn = 6 } } } }").unwrap();
    let defaults = resolve(None).unwrap();
    assert_eq!(config.tui.render_budget.warn, 6.0);
    assert_eq!(
        config.tui.render_budget.danger,
        defaults.tui.render_budget.danger
    );
    assert_eq!(config.tui.latency_window, defaults.tui.latency_window);
}

#[test]
fn zero_leaves_the_buffer_to_the_platform() {
    let config = user("return { buffer = { size = 0 } }").unwrap();
    assert_eq!(config.buffer.size, None);
    // the platform's size steps from whatever it turns out to be
    assert_eq!(config.buffer.ladder(256), [256, 512, 1024]);
}

#[test]
fn the_buffer_size_is_read() {
    assert_eq!(
        user("return { buffer = { size = 128 } }")
            .unwrap()
            .buffer
            .size,
        Some(128)
    );
}

#[test]
fn the_ladder_doubles_from_the_size_up_to_max() {
    let config = user("return { buffer = { size = 48 } }").unwrap();
    assert_eq!(config.buffer.ladder(48), [48, 96, 192, 384, 768]);
    let config = user("return { buffer = { size = 64, max = 512 } }").unwrap();
    assert_eq!(config.buffer.ladder(64), [64, 128, 256, 512]);
}

#[test]
fn a_custom_fallback_builds_its_own_ladder() {
    let config = user(
        "return { buffer = { size = 32, max = 200, fallback = function(n) return n + 48 end } }",
    )
    .unwrap();
    assert_eq!(config.buffer.ladder(32), [32, 80, 128, 176]);
}

#[test]
fn a_bad_fallback_fails_the_load_naming_it() {
    for (source, path, expected) in [
        (
            "return { buffer = { size = 48, fallback = function(n) return n end } }",
            "",
            r#"BufferFallback { at: 1, got: "1" }"#,
        ),
        (
            "return { buffer = { size = 48, fallback = function(n) return n + 0.5 end } }",
            "",
            r#"BufferFallback { at: 1, got: "1.5" }"#,
        ),
        (
            "return { buffer = { size = 48, fallback = function(n) return 'more' end } }",
            "",
            r#"BufferFallback { at: 1, got: "a string" }"#,
        ),
        (
            "return { buffer = { size = 48, fallback = function(n) error('no') end } }",
            "",
            r#"BufferFallbackRun { at: 1, .. }"#,
        ),
        (
            "return { buffer = { size = 2048 } }",
            "",
            r#"BufferSize { size: 2048, max: 1024 }"#,
        ),
        (
            "return { buffer = { fallback = 2 } }",
            "buffer.fallback",
            r#"WrongType { expected: "a function", got: "2" }"#,
        ),
    ] {
        let error = inner(user(source).expect_err(source));
        let got = format!("{:?}", error.kind());
        assert_eq!(fields(&error).join("."), path, "{source}");
        assert!(matches_debug(&got, expected), "{source}: {got}");
    }
}

/// The home folder with `SYNTH_HOME` at `synth_home`, an absolute one
/// made absolute on the host, as `var` does.
fn custom(
    synth_home: &str,
    xdg: Option<&str>,
    home: Option<&str>,
) -> Result<Option<PathBuf>, Error> {
    let dirs = Dirs {
        synth_home: Some(var(synth_home)),
        ..unix(xdg, home)
    };
    dirs.custom()
}

#[test]
fn the_custom_folder_defaults_to_the_data_dir() {
    assert_eq!(
        custom("", Some("/d"), Some("/h")).unwrap(),
        Some(abs("/d/synth"))
    );
    assert_eq!(
        custom("", None, Some("/h")).unwrap(),
        Some(abs("/h/.local/share/synth"))
    );
    assert_eq!(custom("", Some("d"), None).unwrap(), None);
}

#[test]
fn the_template_names_no_folder() {
    let written = template().unwrap();
    assert!(!written.contains("custom_dir"), "{written}");
    assert!(
        written.contains("\t-- editor = \"\", -- editor after"),
        "{written}"
    );
}

#[test]
fn synth_home_takes_absolute_and_home_paths() {
    assert_eq!(
        custom("/music/synth", Some("/d"), Some("/h")).unwrap(),
        Some(abs("/music/synth"))
    );
    assert_eq!(
        custom("~/music", None, Some("/h")).unwrap(),
        Some(abs("/h/music"))
    );
}

#[test]
fn windows_uses_appdata_for_config_and_custom() {
    let dirs = windows(Some("/appdata"), Some("/users/me"));
    assert_eq!(dirs.config(), Some(abs("/appdata")));
    assert_eq!(dirs.custom().unwrap(), Some(abs("/appdata/synth")));
    // with no HOME, ~/ is the user profile
    let moved = Dirs {
        synth_home: Some(var("~/music")),
        ..dirs
    };
    assert_eq!(moved.custom().unwrap(), Some(abs("/users/me/music")));
}

#[test]
fn xdg_wins_on_windows_too() {
    let dirs = Dirs {
        xdg_config: Some(var("/x/config")),
        xdg_data: Some(var("/x/data")),
        ..windows(Some("/appdata"), None)
    };
    assert_eq!(dirs.config(), Some(abs("/x/config")));
    assert_eq!(dirs.data(), Some(abs("/x/data")));
}

#[test]
fn userprofile_stands_in_for_home_only_on_windows() {
    let unix = Dirs {
        userprofile: Some(var("/users/me")),
        ..unix(None, None)
    };
    assert_eq!(unix.home(), None);
}

#[test]
fn a_relative_synth_home_is_named() {
    let error = custom("music", None, Some("/h")).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::SynthHomeRelative { value } if value == "music"),
        "{error}"
    );
    let error = custom("~/music", None, None).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::SynthHomeNoHome),
        "{error}"
    );
}

#[test]
fn a_bad_value_is_named() {
    for (source, path, expected) in [
        (
            "return { buffer = { size = -1 } }",
            "buffer.size",
            r#"OutOfRange { value: -1.0, bound: "at least 0" }"#,
        ),
        (
            "return { buffer = { size = 2.5 } }",
            "buffer.size",
            r#"WrongType { expected: "a whole number", got: "2.5" }"#,
        ),
        (
            "return { buffer = { size = '256' } }",
            "buffer.size",
            r#"WrongType { expected: "a whole number", got: "a string" }"#,
        ),
        (
            "return { buffer_frames = 256 }",
            "",
            r#"UnknownField { field: "buffer_frames", .. }"#,
        ),
        (
            "return { queue = 8 }",
            "queue",
            r#"OutOfRange { value: 8.0, bound: "at least 16" }"#,
        ),
        (
            "return { editor = 5 }",
            "editor",
            r#"WrongType { expected: "a string", got: "5" }"#,
        ),
        (
            "return { custom_dir = '/music' }",
            "",
            r#"UnknownField { field: "custom_dir", .. }"#,
        ),
        (
            "return { tui = 16 }",
            "tui",
            r#"WrongType { expected: "a table", got: "16" }"#,
        ),
        (
            "return { tui = { poll = 0 } }",
            "tui.poll",
            r#"OutOfRange { value: 0.0, bound: "1 to 1000" }"#,
        ),
        (
            "return { tui = { meter_fall = 0 } }",
            "tui.meter_fall",
            r#"OutOfRange { value: 0.0, bound: "above 0" }"#,
        ),
        (
            "return { tui = { meter_floor = 0 } }",
            "tui.meter_floor",
            r#"OutOfRange { value: 0.0, bound: "below 0" }"#,
        ),
        (
            "return { tui = { meter_latency = { window = 0 } } }",
            "tui.meter_latency.window",
            r#"OutOfRange { value: 0.0, bound: "above 0" }"#,
        ),
        (
            "return { tui = { meter_latency = { records = 0 } } }",
            "tui.meter_latency.records",
            r#"OutOfRange { value: 0.0, bound: "1 to 65536" }"#,
        ),
        (
            "return { log = { size = -1 } }",
            "log.size",
            r#"OutOfRange { value: -1.0, bound: "0 to 1048576" }"#,
        ),
        (
            "return { log = { strict = 1 } }",
            "log.strict",
            r#"WrongType { expected: "true or false", got: "1" }"#,
        ),
        (
            "return { tui = { faults = 0 } }",
            "tui.faults",
            r#"OutOfRange { value: 0.0, bound: "1 to 65536" }"#,
        ),
        (
            "return { tui = { log = { queue = 0 } } }",
            "tui.log.queue",
            r#"OutOfRange { value: 0.0, bound: "1 to 65536" }"#,
        ),
        (
            "return { tui = { log = { rows = 0 } } }",
            "tui.log.rows",
            r#"OutOfRange { value: 0.0, bound: "1 to 64" }"#,
        ),
        (
            "return { tui = { log = { history = 0 } } }",
            "tui.log.history",
            r#"OutOfRange { value: 0.0, bound: "1 to 65536" }"#,
        ),
        (
            "return { tui = { source = { stream = 'mic' } } }",
            "",
            r#"UnknownStream { stream: "\"mic\"", expected: "synth.input.audio, synth.output.audio" }"#,
        ),
        (
            "return { input = { audio = { channel = 65 } } }",
            "input.audio.channel",
            r#"OutOfRange { value: 65.0, bound: "0 to 64" }"#,
        ),
        (
            "return { input = { audio = 1 } }",
            "input.audio",
            r#"WrongType { expected: "a table", got: "1" }"#,
        ),
        (
            "return { tui = { source = { channel = -1 } } }",
            "tui.source.channel",
            r#"OutOfRange { value: -1.0, bound: "0 to 64" }"#,
        ),
        (
            "return { tui = { source = { tee = 0 } } }",
            "tui.source.tee",
            r#"OutOfRange { value: 0.0, bound: "1 to 10000" }"#,
        ),
        (
            "return { tui = { scope = { cycles = 0 } } }",
            "tui.scope.cycles",
            r#"OutOfRange { value: 0.0, bound: "0.25 to 64" }"#,
        ),
        (
            "return { tui = { scope = { history = 0 } } }",
            "tui.scope.history",
            r#"OutOfRange { value: 0.0, bound: "1 to 10000" }"#,
        ),
        (
            "return { tui = { spectrum = { size = 128 } } }",
            "tui.spectrum.size",
            r#"OutOfRange { value: 128.0, bound: "256 to 32768" }"#,
        ),
        (
            "return { tui = { spectrum = { size = 3000 } } }",
            "",
            r#"SpectrumSize { size: 3000 }"#,
        ),
        (
            "return { tui = { spectrum = { floor = 0 } } }",
            "tui.spectrum.floor",
            r#"OutOfRange { value: 0.0, bound: "below 0" }"#,
        ),
        (
            "return { tui = { spectrum = { height = 100 } } }",
            "tui.spectrum.height",
            r#"OutOfRange { value: 100.0, bound: "1 to 99" }"#,
        ),
        (
            "return { tui = { meter_latency = { records = 1.5 } } }",
            "tui.meter_latency.records",
            r#"WrongType { expected: "a whole number", got: "1.5" }"#,
        ),
        (
            "return { tui = { meter_latency = { floor = 0 } } }",
            "tui.meter_latency.floor",
            r#"OutOfRange { value: 0.0, bound: "above 0" }"#,
        ),
        (
            "return { tui = { meter_latency = { floor = 100 } } }",
            "tui.meter_latency",
            r#"ConfigOrder { low: "floor", low_value: 100.0, high: "ceil", high_value: 100.0 }"#,
        ),
        (
            "return { tui = { meter_latency = { render = { warn = 10 } } } }",
            "tui.meter_latency.render",
            r#"ConfigOrder { low: "warn", low_value: 10.0, high: "danger", high_value: 10.0 }"#,
        ),
        (
            "return { tui = { meter_latency = { input = { wran = 1 } } } }",
            "tui.meter_latency.input",
            r#"UnknownField { field: "wran", .. }"#,
        ),
        (
            "return { tui = { meter_fps = { danger = 30 } } }",
            "tui.meter_fps",
            r#"ConfigOrder { low: "danger", low_value: 30.0, high: "warn", high_value: 30.0 }"#,
        ),
        (
            "return { tui = { meter_latency = { windw = 1 } } }",
            "tui.meter_latency",
            r#"UnknownField { field: "windw", .. }"#,
        ),
        (
            "return { tui = { pol = 16 } }",
            "tui",
            r#"UnknownField { field: "pol", .. }"#,
        ),
        (
            "return 256",
            "test",
            r#"ReturnNotATable { got: "integer" }"#,
        ),
    ] {
        let error = inner(user(source).expect_err(source));
        let got = format!("{:?}", error.kind());
        assert_eq!(fields(&error).join("."), path, "{source}");
        assert!(matches_debug(&got, expected), "{source}: {got}");
    }
}

#[test]
fn a_config_that_does_not_run_is_matched_by_variant() {
    let error = user("return {").unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::Run { name, .. } if name == "test"),
        "{error}"
    );
    let error = user("return 256").unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::ReturnNotATable { got: "integer" })
            && error.path() == [PathSegment::Field("test".to_string())],
        "{error}"
    );
}

#[test]
fn input_audio_is_a_source_and_its_meter_takes_a_channel() {
    let config =
        user(
        "return { input = { audio = { channel = 2 } }, tui = { source = { stream = synth.input.audio } } }",
    )
            .unwrap();
    assert_eq!(config.input.audio.channel, 2);
    assert_eq!(config.tui.source_stream, StreamName::InputAudio);
}

fn definitions() -> String {
    write::meta(&lua().unwrap()).unwrap()
}

#[test]
fn the_definitions_name_each_class_for_its_path_after_its_fields() {
    let meta = definitions();
    assert!(meta.starts_with("-- settings.lua\n"), "{meta}");
    assert!(!meta.contains("class = "), "{meta}");
    let at = |line: &str| meta.find(line).unwrap_or_else(|| panic!("{line}\n{meta}"));
    assert!(at("---@class synth.ConfigTui\n") < at("---@class synth.Config\n"));
    assert!(at("---@class synth.ConfigTuiSource\n") < at("---@class synth.ConfigTui\n"));
    at("---@class synth.ConfigInputAudio\n");
    at("---@field render? synth.ConfigTuiMeterLatencyRender ms, pushed until the callback applied it\n");
    at("---@field queue? integer events queued from input.* for the audio thread\n");
    at("---@field stream? synth.input.audio|synth.output.audio scope stream at start\n");
    at("---@field meter_fps? synth.ConfigTuiMeterFps frames per second; the view warns below these\n");
    at("---@field tui? synth.ConfigTui\n");
    let template = template().unwrap();
    assert!(template.contains("\n---@type synth.Config\nreturn {\n"));
}

/// An empty folder for one test.
fn scratch(test: &str) -> TempDir {
    let dir = TempDir::new(&format!("config-{test}"));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `.luarc.json` holding `source`, or none, against the folder `/d/meta`.
fn luarc_of(test: &str, source: Option<&str>) -> Luarc {
    let dir = scratch(test);
    let path = dir.join(".luarc.json");
    if let Some(source) = source {
        std::fs::write(&path, source).unwrap();
    }
    luarc(&path, &abs("/d/meta")).unwrap()
}

fn settings(source: &str) -> serde_json::Value {
    serde_json::from_str(source).unwrap()
}

#[test]
fn a_missing_luarc_gets_the_runtime_and_the_folder() {
    let Luarc::Missing(source) = luarc_of("luarc-missing", None) else {
        panic!("not missing");
    };
    let json = settings(&source);
    assert_eq!(json["runtime.version"], "LuaJIT");
    assert_eq!(json["runtime.path"], settings(r#"["?.lua", "?/init.lua"]"#));
    let folder = abs("/d/meta").display().to_string();
    assert_eq!(json["workspace.library"], serde_json::json!([folder]));
}

#[test]
fn a_luarc_without_the_folder_gains_only_that_entry() {
    let folder = abs("/d/meta").display().to_string();
    for (source, library) in [
        (
            r#"{"runtime.version": "Lua 5.4", "workspace.library": ["/x"]}"#,
            "/workspace.library",
        ),
        (r#"{"runtime.version": "Lua 5.4"}"#, "/workspace.library"),
        (
            r#"{"runtime.version": "Lua 5.4", "workspace": {"library": ["/x"], "a": 1}}"#,
            "/workspace/library",
        ),
    ] {
        let Luarc::Lacks(added) = luarc_of("luarc-lacks", Some(source)) else {
            panic!("{source}: not lacking");
        };
        let (mut before, after) = (settings(source), settings(&added));
        match before.pointer_mut(library) {
            Some(serde_json::Value::Array(entries)) => entries.push(folder.clone().into()),
            _ => before[&library[1..]] = serde_json::json!([folder]),
        }
        assert_eq!(after, before, "{source}");
    }
}

#[test]
fn a_luarc_naming_the_folder_is_left() {
    let folder = serde_json::Value::String(abs("/d/meta/").display().to_string());
    for source in [
        format!(r#"{{"workspace.library": [{folder}]}}"#),
        format!(r#"{{"workspace": {{"library": ["/x", {folder}]}}}}"#),
    ] {
        assert_eq!(
            luarc_of("luarc-loads", Some(&source)),
            Luarc::Loads,
            "{source}"
        );
    }
}

#[test]
fn a_luarc_that_is_not_settings_is_an_error() {
    let dir = scratch("luarc-bad");
    let path = dir.join(".luarc.json");
    for source in ["{", "[]", r#"{"workspace.library": "/x"}"#] {
        std::fs::write(&path, source).unwrap();
        let error = luarc(&path, &abs("/d/meta")).unwrap_err();
        assert!(
            matches!(
                error.kind(),
                ErrorKind::Json { .. } | ErrorKind::Luarc { .. }
            ),
            "{source}: {error}"
        );
    }
}

#[test]
fn the_library_line_is_json() {
    let line = library_line(&abs("/d/meta"));
    let json = settings(&format!("{{{line}}}"));
    let folder = abs("/d/meta").display().to_string();
    assert_eq!(json["workspace.library"], serde_json::json!([folder]));
}

#[test]
fn a_config_sees_synth_as_a_global() {
    let source = "return { queue = synth.scene and 32 or 64 }";
    assert_eq!(resolve(Some((source, "test"))).unwrap().queue, 32);
}

/// `source`, of this release, in a file.
fn current(source: &str) -> String {
    format!(
        "return {{ version = '{}', {source} }}",
        env!("CARGO_PKG_VERSION")
    )
}

/// The error a file out of date wraps, or `error`.
fn inner(error: Error) -> Error {
    match error.kind() {
        ErrorKind::ConfigOutdated { source, .. } => (**source).clone(),
        _ => error,
    }
}

/// The field names on `error`'s path.
fn fields(error: &Error) -> Vec<&str> {
    error
        .path()
        .iter()
        .map(|segment| match segment {
            PathSegment::Field(name) => name.as_str(),
            other => panic!("{other:?}"),
        })
        .collect()
}

#[test]
fn an_unknown_stream_names_the_streams() {
    let error = user(&current("tui = { source = { stream = 'output' } }")).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::UnknownStream { stream, expected }
            if stream == "\"output\"" && expected == "synth.input.audio, synth.output.audio"),
        "{:?}",
        error.kind()
    );
}

#[test]
fn an_old_output_stream_loads_as_output_audio() {
    let dir = scratch("old-stream");
    let custom = dir.join("synth");
    std::fs::create_dir_all(&custom).unwrap();
    let old = "return { tui = { source = { stream = 'output', channel = 1 } } }";
    std::fs::write(custom.join("settings.lua"), old).unwrap();
    let config = config_in(&unix(Some(dir.to_str().unwrap()), None)).unwrap();
    assert_eq!(config.tui.source_stream, StreamName::OutputAudio);
    assert_eq!(config.tui.source_channel, 1);
    assert_eq!(config.custom, Some(custom));
}

#[test]
fn an_old_file_that_still_fails_says_it_is_out_of_date() {
    let error = user("return { tui = { source = { stream = 'nope' } } }").unwrap_err();
    let ErrorKind::ConfigOutdated { name, source } = error.kind() else {
        panic!("{:?}", error.kind());
    };
    assert_eq!(name, "test");
    assert!(
        matches!(source.kind(), ErrorKind::UnknownStream { stream, .. } if stream == "\"nope\""),
        "{:?}",
        source.kind()
    );
    let error = user(&current("tui = { source = { stream = 'nope' } }")).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::UnknownStream { .. }),
        "{:?}",
        error.kind()
    );
}

#[test]
fn an_old_output_stream_rebuilds_as_output_audio_and_loads() {
    let old = "return { tui = { source = { stream = 'output', channel = 1 } } }";
    let rebuilt = rebuilt(old);
    assert!(
        rebuilt.contains("\tstream = synth.output.audio, -- "),
        "{rebuilt}"
    );
    let config = resolve(Some((&rebuilt, "test"))).unwrap();
    assert_eq!(config.tui.source_stream, StreamName::OutputAudio);
    assert_eq!(config.tui.source_channel, 1);
}

/// `source`'s table after `list`'s changes since `since`, as Lua sees it,
/// read back through `get`, a chunk given the table as `...`.
fn migrated(list: &str, source: &str, since: Option<&str>, get: &str) -> String {
    let lua = lua().unwrap();
    let list: mlua::Table = lua.load(list).eval().unwrap();
    let table: mlua::Table = lua.load(source).eval().unwrap();
    let since = since.map(|since| semver::Version::parse(since).unwrap());
    migrate::apply(&lua, &list, &table, since.as_ref()).unwrap();
    lua.load(get).call::<String>(table).unwrap()
}

/// The stream as text: a constant by its path.
const STREAM: &str = r#"local t = ...
local s = t.tui.source.stream
local meta = type(s) == "table" and getmetatable(s)
return meta and meta.constant or tostring(s)"#;

/// `source`'s stream after the built-in changes since `since`.
fn built_in_migrated(source: &str, since: Option<&semver::Version>) -> String {
    let lua = lua().unwrap();
    let list = migrate::list(&lua).unwrap();
    let table: mlua::Table = lua.load(source).eval().unwrap();
    migrate::apply(&lua, &list, &table, since).unwrap();
    lua.load(STREAM).call::<String>(table).unwrap()
}

#[test]
fn the_old_stream_strings_become_constants() {
    for (old, constant) in [
        ("output", "synth.output.audio"),
        ("capture", "synth.input.audio"),
    ] {
        let source = format!("return {{ tui = {{ source = {{ stream = '{old}' }} }} }}");
        assert_eq!(built_in_migrated(&source, None), constant);
    }
}

#[test]
fn a_constant_is_known_by_identity_not_by_shape() {
    let error = user(&current("tui = { source = { stream = {} } }")).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::UnknownStream { stream, .. } if stream == "a table"),
        "{:?}",
        error.kind()
    );
    let config = user(&current(
        "tui = { source = { stream = synth.input.audio } }",
    ))
    .unwrap();
    assert_eq!(config.tui.source_stream, StreamName::InputAudio);
}

#[test]
fn a_current_file_is_untouched() {
    let source = "return { tui = { source = { stream = 'output' } } }";
    assert_eq!(built_in_migrated(source, Some(&built_in())), "output");
}

const STACKED: &str = r#"return {
    { "0.21.0", { { rename = "tui.source.stream", from = "output", to = "output.audio" } } },
    { "0.22.0", {
        { rename = "tui.source.stream", from = "output.audio", to = "out" },
        { move = "tui.source.stream", to = "tui.scope.stream" },
    } },
}"#;

const MOVED: &str = "local t = ... return tostring(t.tui.source.stream) .. ' ' .. tostring(t.tui.scope and t.tui.scope.stream)";

#[test]
fn later_entries_stack_on_earlier_ones() {
    let old = "return { tui = { source = { stream = 'output' } } }";
    assert_eq!(migrated(STACKED, old, None, MOVED), "nil out");
    let mid = "return { tui = { source = { stream = 'output.audio' } } }";
    assert_eq!(migrated(STACKED, mid, Some("0.21.0"), MOVED), "nil out");
    assert_eq!(
        migrated(STACKED, mid, Some("0.22.0"), MOVED),
        "output.audio nil"
    );
}

#[test]
fn a_rename_leaves_other_values_and_missing_options_alone() {
    let other = "return { tui = { source = { stream = 'mic' } } }";
    assert_eq!(built_in_migrated(other, None), "mic");
    let get = "local t = ... return tostring(t.tui)";
    assert_eq!(migrated(STACKED, "return {}", None, get), "nil");
}

#[test]
fn the_built_in_changes_are_in_order_and_released_by_the_options() {
    let lua = lua().unwrap();
    let list = migrate::list(&lua).unwrap();
    let mut last: Option<semver::Version> = None;
    for release in list.sequence_values::<mlua::Table>() {
        let text: String = release.unwrap().get(1).unwrap();
        let version = semver::Version::parse(&text).unwrap();
        assert!(last.as_ref().is_none_or(|last| *last < version), "{text}");
        assert!(version <= built_in(), "{text}");
        last = Some(version);
    }
    assert!(last.is_some());
}

#[test]
fn folders_are_synth_under_each_directory() {
    let dirs = Dirs {
        xdg_config: Some(var("/c")),
        xdg_data: Some(var("/d")),
        xdg_state: Some(var("/s")),
        ..unix(None, Some("/h"))
    };
    assert_eq!(
        folders_in(&dirs),
        ["/c/synth", "/d/synth", "/s/synth"].map(abs)
    );
    assert_eq!(
        folders_in(&unix(None, Some("/h"))),
        [
            "/h/.config/synth",
            "/h/.local/share/synth",
            "/h/.local/state/synth"
        ]
        .map(abs)
    );
    assert_eq!(
        folders_in(&windows(Some("/appdata"), None)),
        [abs("/appdata/synth")]
    );
    assert!(folders_in(&unix(None, None)).is_empty());
}

#[test]
fn folders_include_synth_home_outside_them() {
    let moved = |synth_home: &str| Dirs {
        synth_home: Some(var(synth_home)),
        ..unix(None, Some("/h"))
    };
    let bases = [
        "/h/.config/synth",
        "/h/.local/share/synth",
        "/h/.local/state/synth",
    ];
    let mut expected = bases.map(abs).to_vec();
    expected.push(abs("/h/music"));
    assert_eq!(folders_in(&moved("/h/music")), expected);
    assert_eq!(
        folders_in(&moved("/h/.local/share/synth/mine")),
        bases.map(abs),
        "inside a folder already named"
    );
    // purging these would take the home folder with them
    assert_eq!(folders_in(&moved("/h")), bases.map(abs));
    assert_eq!(folders_in(&moved("/")), bases.map(abs));
}

#[test]
fn a_rebuild_drops_options_this_version_no_longer_has_and_names_them() {
    let source = "return { version = '0.0.1', queue = 512, buffer_frames = 64, \
                  output = { audio = { watchdog = { retry_min = 200 } } } }";
    let rebuilt = rebuild(source, "test").unwrap();
    let text = rebuilt.text.unwrap();
    assert!(text.contains("\tqueue = 512,"), "{text}");
    assert!(!text.contains("buffer_frames"), "{text}");
    assert!(!text.contains("retry_min"), "{text}");
    assert_eq!(
        rebuilt.dropped,
        ["buffer_frames", "output.audio.watchdog.retry_min"]
    );
}

#[test]
fn a_rebuild_that_fails_after_pruning_still_names_what_it_dropped() {
    let source = "return { version = '0.0.1', queue = 8, buffer_frames = 64 }";
    let rebuilt = rebuild(source, "test").unwrap();
    assert_eq!(rebuilt.dropped, ["buffer_frames"]);
    assert!(rebuilt.text.is_err());
}

#[test]
fn loading_an_old_file_with_an_unknown_option_still_fails() {
    let error = inner(user("return { version = '0.0.1', buffer_frames = 64 }").unwrap_err());
    assert!(
        matches!(error.kind(), ErrorKind::UnknownField { field, .. } if field == "buffer_frames"),
        "{:?}",
        error.kind()
    );
}
