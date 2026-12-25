use std::path::Path;
use std::process::{Command, Output};
use std::time::Duration;

use dawesome::install::{InstallReport, UninstallReport};
use dawesome::log::read::Entry;
use dawesome::spec::Severity;
use dawesome::view::report::{
    Check, Checks, Custom, EditPath, FileAction, Luarc, SyncPlan, Version,
};

/// Runs a binary this test just copied. Linux ETXTBSY race: a fork from
/// another test thread can hold the copy's write fd until it execs, so a
/// busy file is retried a few times; any other error fails at once.
fn output(command: &mut Command) -> Output {
    for _ in 0..4 {
        match command.output() {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                std::thread::sleep(Duration::from_millis(50));
            }
            out => return out.expect("run dawesome"),
        }
    }
    command.output().expect("run dawesome")
}

/// `--version` and `version` print one line a script can split on the space.
#[test]
fn version() {
    let expected = format!("dawesome {}\n", dawesome::release::VERSION);
    let state = scratch("version");
    for arg in ["--version", "version"] {
        let out = Command::new(env!("CARGO_BIN_EXE_dawesome"))
            .arg(arg)
            // every command records to the log
            .env(dawesome::env::XDG_STATE_HOME, state.path())
            .env_remove(dawesome::env::DAWESOME_HOME)
            .output()
            .expect("run dawesome");
        assert!(out.status.success(), "{arg}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{arg}");
    }
}

/// `install --json` and `uninstall --json` read as their reports, and
/// the installed copy's `uninstall` removes it; what they do to PATH is
/// unit tested. The user PATH has no fake, so nothing touches it.
#[test]
fn install_then_uninstall() {
    let temp = scratch("install");
    let root = temp.path();
    let (src, bin, home) = (root.join("src"), root.join("bin"), root.join("home"));
    std::fs::create_dir_all(&src).unwrap();
    let file = format!("dawesome{}", std::env::consts::EXE_SUFFIX);
    let exe = src.join(&file);
    std::fs::copy(env!("CARGO_BIN_EXE_dawesome"), &exe).unwrap();
    let run = |exe: &Path, args: &[&str]| {
        let out = output(
            Command::new(exe)
                .args(args)
                .stdin(std::process::Stdio::null())
                .env(dawesome::env::XDG_BIN_HOME, &bin)
                .env(dawesome::env::HOME, &home)
                .env(dawesome::env::USERPROFILE, &home)
                .env(dawesome::env::XDG_CONFIG_HOME, home.join(".config"))
                .env(dawesome::env::XDG_STATE_HOME, home.join(".local/state"))
                .env_remove(dawesome::env::DAWESOME_HOME)
                .env(dawesome::env::SHELL, "/bin/zsh"),
        );
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    };

    let out = run(&exe, &["install", "--no-modify-path", "--json"]);
    let installed: InstallReport = serde_json::from_str(&out).expect(&out);
    let copy = bin.join(&file);
    assert_eq!(installed.path, copy);
    let canonical = copy.canonicalize().unwrap();
    let out = run(&copy, &["uninstall", "--json"]);
    let removed: UninstallReport = serde_json::from_str(&out).expect(&out);
    assert_eq!(removed.binary, Some(canonical));
    assert!(!copy.exists());
}

/// `uninstall --purge` off a terminal, with no one to ask, removes
/// nothing and says so in its report.
#[test]
fn uninstall_purge_without_a_terminal_keeps_everything() {
    let temp = scratch("purge");
    let root = temp.path();
    let (bin, home) = (root.join("bin"), root.join("home"));
    std::fs::create_dir_all(&bin).unwrap();
    let exe = bin.join(format!("dawesome{}", std::env::consts::EXE_SUFFIX));
    std::fs::copy(env!("CARGO_BIN_EXE_dawesome"), &exe).unwrap();
    let data = home.join("data").join("dawesome");
    std::fs::create_dir_all(&data).unwrap();
    let out = output(
        Command::new(&exe)
            .args(["uninstall", "--purge", "--json"])
            .stdin(std::process::Stdio::null())
            .env(dawesome::env::XDG_BIN_HOME, &bin)
            .env(dawesome::env::HOME, &home)
            .env(dawesome::env::USERPROFILE, &home)
            .env(dawesome::env::XDG_DATA_HOME, home.join("data"))
            .env(dawesome::env::XDG_STATE_HOME, home.join("state"))
            .env(dawesome::env::XDG_CONFIG_HOME, home.join("config"))
            .env_remove(dawesome::env::DAWESOME_HOME),
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let kept: UninstallReport = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(kept, UninstallReport::default());
    assert!(exe.exists() && data.exists());
}

/// A command's stdout and stderr, run with `home` as every XDG folder
/// and `settings` as settings.lua in the default home folder, which dawesome
/// creates first, never at a terminal.
fn dawesome(home: &Path, settings: &str, args: &[&str]) -> (bool, String, String) {
    let dir = home.join("data").join("dawesome");
    if !dir.exists() {
        // dawesome writes the stock files only into a folder it creates
        let (ok, _, err) = dawesome_in(home, None, &["edit", "--sync"]);
        assert!(ok, "{err}");
    }
    std::fs::write(dir.join("settings.lua"), settings).unwrap();
    dawesome_in(home, None, args)
}

/// A command's stdout and stderr, as for [`dawesome`], with `DAWESOME_HOME` at
/// `custom` when given; nothing is written first.
fn dawesome_in(home: &Path, custom: Option<&Path>, args: &[&str]) -> (bool, String, String) {
    let out = run_in(home, custom, args);
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// The exit code of a command run as for [`dawesome`].
fn code(home: &Path, settings: &str, args: &[&str]) -> Option<i32> {
    dawesome(home, settings, &["version"]);
    run_in(home, None, args).status.code()
}

/// The exit code clap gives a usage error.
const USAGE: Option<i32> = Some(2);

fn run_in(home: &Path, custom: Option<&Path>, args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_dawesome"));
    match custom {
        Some(custom) => command.env(dawesome::env::DAWESOME_HOME, custom),
        None => command.env_remove(dawesome::env::DAWESOME_HOME),
    };
    command
        .args(args)
        .stdin(std::process::Stdio::null())
        .env(dawesome::env::HOME, home)
        .env(dawesome::env::APPDATA, home.join("appdata"))
        .env(dawesome::env::XDG_CONFIG_HOME, home.join("config"))
        .env(dawesome::env::XDG_DATA_HOME, home.join("data"))
        .env(dawesome::env::XDG_STATE_HOME, home.join("state"))
        .env(dawesome::env::VISUAL, "true")
        .env_remove(dawesome::env::RUST_LOG)
        .output()
        .expect("run dawesome")
}

/// Named `dawesome-cli-{name}-*` so leftovers from a killed run stay
/// recognizable.
fn scratch(name: &str) -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix(&format!("dawesome-cli-{name}-"))
        .tempdir()
        .unwrap()
}

/// Whether a command's `--json` and `--toml` outputs read as its result.
type Parse = fn(&str, &str) -> Result<(), String>;

fn parses<T: serde::de::DeserializeOwned>(json: &str, toml: &str) -> Result<(), String> {
    serde_json::from_str::<T>(json).map_err(|e| e.to_string())?;
    toml::from_str::<T>(toml).map_err(|e| e.to_string())?;
    Ok(())
}

/// Each command's `--json` and `--toml` read as its result, and its pretty output is
/// what people read; prompts and notices never reach stdout.
#[test]
fn every_command_prints_each_format() {
    let temp = scratch("formats");
    let home = temp.path();
    let current = format!("return {{ version = \"{}\" }}", dawesome::release::VERSION);
    // a home folder of its own, whose stock lick scene `check` writes first
    let moved = home.join("moved");
    let moved = Some(moved.as_path());
    let commands: [(Option<&Path>, &[&str], Parse); 8] = [
        (None, &["version"], parses::<Version>),
        (moved, &["check", "lick"], parses::<Check>),
        (moved, &["check"], parses::<Checks>),
        (moved, &["check", "wave"], parses::<Checks>),
        (None, &["edit", "--path"], parses::<EditPath>),
        (None, &["edit", "settings", "--path"], parses::<EditPath>),
        (None, &["edit", "--sync"], parses::<Custom>),
        (None, &["edit", "settings"], parses::<Custom>),
    ];
    for (custom, args, parse) in commands {
        let run = |args: &[&str]| match custom {
            Some(_) => dawesome_in(home, custom, args),
            None => dawesome(home, &current, args),
        };
        let (ok, pretty, err) = run(args);
        assert!(ok, "{args:?}: {err}");
        assert!(serde_json::from_str::<serde_json::Value>(&pretty).is_err());
        let json: Vec<_> = [args, &["--json"]].concat();
        let (ok, out, err) = run(&json);
        assert!(ok, "{json:?}: {err}");
        let toml: Vec<_> = [&["--toml"], args].concat();
        let (ok, toml_out, err) = run(&toml);
        assert!(ok, "{toml:?}: {err}");
        parse(&out, &toml_out).unwrap_or_else(|e| panic!("{args:?} {e}: {out}\n{toml_out}"));
    }

    let (_, out, _) = dawesome_in(home, moved, &["check", "lick"]);
    assert!(!out.contains('\x1b'), "color off a terminal: {out}");
    let (_, out, _) = dawesome_in(home, moved, &["check", "lick", "--json"]);
    let check: Check = serde_json::from_str(&out).expect(&out);
    assert!(check.ok);
    let (_, out, _) = dawesome(home, &current, &["--json", "version"]);
    let version: Version = serde_json::from_str(&out).expect(&out);
    assert_eq!(version.version, dawesome::release::VERSION);

    // `edit settings` only opens an old file; `edit --sync` adds the newer
    // options
    let old = "return { version = \"0.20.0\" }";
    let rebuilt = |edit: &Custom| edit.files.iter().any(|file| file.path == "settings.lua");
    let (ok, out, err) = dawesome(home, old, &["edit", "settings", "--toml"]);
    assert!(ok, "{err}");
    let edit: Custom = toml::from_str(&out).expect(&out);
    assert!(!rebuilt(&edit), "{edit:?}");
    assert!(edit.settings.and_then(|settings| settings.file).is_some());
    let (ok, out, err) = dawesome(home, old, &["edit", "--sync", "--toml"]);
    assert!(ok, "{err}");
    let edit: Custom = toml::from_str(&out).expect(&out);
    assert!(rebuilt(&edit), "{edit:?}");
}

/// `--json` and `--toml` exclude each other, before or after the command;
/// `tui`, which has no result, accepts either and ignores it.
#[test]
fn format_flags() {
    let temp = scratch("flags");
    let home = temp.path();
    let config = format!("return {{ version = \"{}\" }}", dawesome::release::VERSION);
    assert_eq!(code(home, &config, &["--json", "version", "--toml"]), USAGE);
    // a command with no result ignores them: tui gets as far as its
    // terminal check, which refuses here, as stdin and stdout are not one
    assert_eq!(code(home, &config, &["tui", "--toml"]), Some(1));
    assert_eq!(
        code(home, &config, &["--pretty", "version"]),
        USAGE,
        "--pretty is not a flag"
    );
    // the log flags sit beside them
    let (ok, out, err) = dawesome(home, &config, &["-v", "version", "--json"]);
    assert!(ok, "{err}");
    serde_json::from_str::<Version>(&out).expect(&out);
    let (ok, out, err) = dawesome(home, &config, &["--toml", "--log-level", "warn", "version"]);
    assert!(ok, "{err}");
    toml::from_str::<Version>(&out).expect(&out);
}

/// `log` writes JSON lines, oldest first, to report.jsonl beside the log
/// and prints its path; `--out` names another file, or `-` for stdout,
/// in the same shape; `--json` changes nothing.
#[test]
fn log_writes_a_report() {
    let temp = scratch("log-report");
    let home = temp.path();
    let state = home.join("state").join("dawesome");
    std::fs::create_dir_all(&state).unwrap();
    let event = |time: &str, message: &str| {
        format!(
            r#"{{"timestamp":"{time}","level":"WARN","fields":{{"message":"{message}","frames":64}}}}"#
        )
    };
    let lines = [
        event("2026-12-15T10:00:01Z", "second"),
        event("2026-12-15T10:00:00Z", "first"),
    ];
    std::fs::write(state.join("log.jsonl"), lines.join("\n") + "\n").unwrap();
    let log = |more: &[&str]| {
        let only = [
            "log",
            "--no-pipewire",
            "--no-wireplumber",
            "--no-kernel",
            "--no-coreaudio",
        ];
        let (ok, out, err) = dawesome_in(home, None, &[&only[..], more].concat());
        assert!(ok, "{more:?}: {err}");
        out
    };
    let entries = |json: &str| -> Vec<Entry> {
        json.lines()
            .map(|line| serde_json::from_str(line).expect(line))
            .collect()
    };

    let report = state.join("report.jsonl");
    assert_eq!(log(&[]), format!("{}\n", report.display()));
    let json = std::fs::read_to_string(&report).unwrap();
    let read = entries(&json);
    let messages: Vec<&str> = read.iter().map(|entry| entry.message.as_str()).collect();
    assert_eq!(messages, ["first", "second"]);
    assert_eq!(
        read[0].time,
        dawesome::log::read::parse_time("2026-12-15T10:00:00Z").unwrap()
    );
    assert_eq!(read[0].source, "dawesome");
    assert_eq!(read[0].fields.get("frames"), Some(&serde_json::json!(64)));

    let elsewhere = home.join("bug.jsonl");
    let path = elsewhere.to_str().unwrap();
    assert_eq!(log(&["--out", path]), format!("{path}\n"));
    assert_eq!(std::fs::read_to_string(&elsewhere).unwrap(), json);

    let stdout = log(&["--out", "-"]);
    assert_eq!(stdout, json, "one shape everywhere");
    assert_eq!(log(&["--out", "-", "--json"]), json);
    #[derive(serde::Deserialize)]
    struct Events {
        event: Vec<Entry>,
    }
    let toml: Events = toml::from_str(&log(&["--out", "-", "--toml"])).unwrap();
    assert_eq!(toml.event, read);
}

/// A warning is in `check --json`'s result and fails only `check --strict`;
/// pretty draws it on stderr.
#[test]
fn check_warnings_are_data() {
    let temp = scratch("warnings");
    let home = temp.path();
    let config = format!("return {{ version = \"{}\" }}", dawesome::release::VERSION);
    let scene = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/lua/warn/log_warn_at_the_callers_line.lua");
    let scene = scene.to_str().unwrap();
    let (ok, _, err) = dawesome(home, &config, &["check", scene]);
    assert!(ok, "a warning passes check");
    assert!(!err.is_empty());
    let (ok, _, _) = dawesome(home, &config, &["check", scene, "--strict"]);
    assert!(!ok, "a warning fails check --strict");
    let (ok, out, _) = dawesome(home, &config, &["check", scene, "--json"]);
    assert!(ok);
    let check: Check = serde_json::from_str(&out).expect(&out);
    assert!(!check.ok);
    let warning = &check.diagnostics[0];
    assert_eq!(warning.severity, Severity::Warn);
    // the scene's own message and fields
    assert_eq!(warning.message, "cutoff");
    assert_eq!(warning.fields.get("hz"), Some(&serde_json::json!(800)));
}

/// `dawesome check` on the verbose case scene, with a fake home; its stdout,
/// and the log it recorded.
fn checked(home: &std::path::Path, args: &[&str]) -> (String, String) {
    let state = home.join(".local/state");
    let _ = std::fs::remove_dir_all(&state);
    let out = Command::new(env!("CARGO_BIN_EXE_dawesome"))
        .args(args)
        .env(dawesome::env::HOME, home)
        .env(dawesome::env::XDG_CONFIG_HOME, home.join(".config"))
        .env(dawesome::env::XDG_DATA_HOME, home.join(".local/share"))
        .env(dawesome::env::XDG_STATE_HOME, &state)
        .env_remove(dawesome::env::DAWESOME_HOME)
        .env_remove(dawesome::env::RUST_LOG)
        .output()
        .expect("run dawesome");
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let log = std::fs::read_to_string(state.join("dawesome/log.jsonl")).unwrap_or_default();
    (String::from_utf8_lossy(&out.stdout).into_owned(), log)
}

const VERBOSE: &str = "tests/lua/cases/check_shows_debug_only_when_verbose.lua";

/// `check` shows info, and debug only with `-v`, given before or after
/// the command; neither fails it.
#[test]
fn check_shows_debug_only_when_verbose() {
    let temp = scratch("verbose");
    let home = temp.path();
    let (quiet, _) = checked(home, &["check", "--report", VERBOSE]);
    // the scene logs one debug line, which only `-v` adds
    for args in [
        ["check", "--report", "-v", VERBOSE],
        ["-v", "check", "--report", VERBOSE],
    ] {
        let (verbose, _) = checked(home, &args);
        assert_eq!(
            verbose.lines().count(),
            quiet.lines().count() + 1,
            "{args:?}\n{quiet}\n{verbose}"
        );
    }
}

/// The log records every level on every command, `check` included, unless
/// `--log-level` says otherwise.
#[test]
fn check_records_every_level_unless_told_otherwise() {
    let temp = scratch("record");
    let home = temp.path();
    // dawesome writes the stock files only into a folder it creates
    checked(home, &["edit", "--sync"]);
    let settings = format!(
        "return {{ version = \"{}\", log = {{ level = daw.log.level.debug }} }}",
        dawesome::release::VERSION
    );
    std::fs::write(home.join(".local/share/dawesome/settings.lua"), settings).unwrap();
    let (_, log) = checked(home, &["check", VERBOSE]);
    assert_eq!(scene_levels(&log), ["INFO", "DEBUG"], "{log}");
    let (_, log) = checked(home, &["--log-level", "info", "check", VERBOSE]);
    assert_eq!(scene_levels(&log), ["INFO"], "{log}");
}

/// The level of each line the scene logged, in order.
fn scene_levels(log: &str) -> Vec<String> {
    log.lines()
        .map(|line| dawesome::log::read::dawesome(line).expect(line))
        .filter(|entry| entry.target.as_deref() == Some("script"))
        .map(|entry| entry.level)
        .collect()
}

/// `edit` lists each file by its path in the folder and what it did.
#[test]
fn edit_lists_files_under_the_folder() {
    let temp = scratch("custom-list");
    let home = temp.path();
    let synced = || {
        let (ok, out, err) = dawesome_in(home, None, &["edit", "--sync", "--json"]);
        assert!(ok, "{err}");
        serde_json::from_str::<Custom>(&out).expect(&out)
    };
    let edit = synced();
    let added = files(&edit, FileAction::Added);
    for path in ["scene/lick.lua", "wave/sine.lua", "settings.lua"] {
        assert!(added.contains(&path), "{edit:?}");
    }
    assert!(
        !added
            .iter()
            .any(|path| path.starts_with("device/") && *path != "device/README.md"),
        "only a session writes devices: {edit:?}"
    );
    assert!(matches!(edit.luarc, Some(Luarc::Wrote { .. })), "{edit:?}");
    // the folder as the user would type it: `~` for HOME, off Windows
    let location = match cfg!(windows) {
        true => home.join("data").join("dawesome").display().to_string(),
        false => "~/data/dawesome".to_string(),
    };
    assert_eq!(edit.location, location);
    let edit = synced();
    assert_eq!(edit.files, [], "nothing changed");
}

/// The path of each file in `edit`'s result that it gave `action`.
fn files(edit: &Custom, action: FileAction) -> Vec<&str> {
    edit.files
        .iter()
        .filter(|file| file.action == action)
        .map(|file| file.path.as_str())
        .collect()
}

/// `edit` runs the editor in DAWESOME_HOME, for the folder and for a named
/// file, whatever folder dawesome itself was run from.
#[cfg(unix)]
#[test]
fn the_editor_starts_in_dawesome_home() {
    use std::os::unix::fs::PermissionsExt;
    let temp = scratch("editor-cwd");
    let home = temp.path();
    let dir = home.join("data").join("dawesome");
    let elsewhere = home.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let out = home.join("seen");
    let editor = home.join("editor.sh");
    std::fs::write(
        &editor,
        "#!/bin/sh\npwd -P > \"$SEEN\"\necho \"$1\" >> \"$SEEN\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&editor, std::fs::Permissions::from_mode(0o755)).unwrap();
    let edit = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_dawesome"))
            .args(args)
            .current_dir(&elsewhere)
            .stdin(std::process::Stdio::null())
            .env("HOME", home)
            .env("XDG_DATA_HOME", home.join("data"))
            .env("XDG_STATE_HOME", home.join("state"))
            .env("VISUAL", &editor)
            .env("SEEN", &out)
            .env_remove("DAWESOME_HOME")
            .env_remove("RUST_LOG")
            .output()
            .expect("run dawesome")
    };
    for (args, opened) in [
        (&["edit"][..], dir.clone()),
        (&["edit", "lick"][..], dir.join("scene").join("lick.lua")),
        (
            &["edit", "wave/triangle"][..],
            dir.join("wave").join("triangle.lua"),
        ),
    ] {
        let run = edit(args);
        assert!(
            run.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&run.stderr)
        );
        let seen = std::fs::read_to_string(&out).unwrap();
        let mut lines = seen.lines();
        let cwd = std::path::PathBuf::from(lines.next().unwrap());
        assert_eq!(cwd, dir.canonicalize().unwrap(), "{args:?}");
        assert_eq!(lines.next(), Some(opened.to_str().unwrap()), "{args:?}");
    }
    // a name with no file is an error, never a new file
    std::fs::remove_file(&out).unwrap();
    assert!(!edit(&["edit", "instrument/none"]).status.success());
    assert!(!out.exists(), "editor ran");
}

/// Each line of the log `home`'s run recorded.
fn log_entries(home: &Path) -> Vec<Entry> {
    let log = std::fs::read_to_string(home.join("state/dawesome/log.jsonl")).unwrap_or_default();
    log.lines()
        .filter_map(dawesome::log::read::dawesome)
        .collect()
}

/// A diagnostic's kind, as the log records it.
fn diagnostic_kinds(home: &Path) -> Vec<String> {
    log_entries(home)
        .into_iter()
        .filter(|entry| entry.target.as_deref() == Some(dawesome::diagnostic::events::TARGET))
        .filter_map(|entry| Some(entry.fields.get("kind")?.as_str()?.to_string()))
        .collect()
}

/// A command's failure lands in the log as a diagnostic, and on stderr.
#[test]
fn a_failed_command_is_logged() {
    let temp = scratch("failed");
    let home = temp.path();
    let (ok, _, err) = dawesome(home, "return {}", &["edit", "instrument/none"]);
    assert!(!ok);
    assert!(!err.is_empty());
    assert_eq!(diagnostic_kinds(home).len(), 1, "{err}");
}

/// `check` logs each scene warning as a diagnostic as well as drawing it.
#[test]
fn check_logs_its_warnings() {
    let temp = scratch("check-logged");
    let home = temp.path();
    let current = format!("return {{ version = \"{}\" }}", dawesome::release::VERSION);
    let scene = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/lua/warn/a_keyboard_connected_to_nothing.lua");
    let (ok, _, err) = dawesome(home, &current, &["check", scene.to_str().unwrap()]);
    assert!(ok, "{err}");
    assert!(!err.is_empty());
    assert_eq!(diagnostic_kinds(home), ["keyboard_unconnected"]);
}

/// `play` logs a scene's warnings before it plays. It needs an output
/// device, and plays through it.
#[test]
#[ignore = "plays audio on the default output"]
fn play_reports_scene_warnings_before_playing() {
    let temp = scratch("play-warned");
    let home = temp.path();
    let current = format!("return {{ version = \"{}\" }}", dawesome::release::VERSION);
    let scene = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/lua/warn/a_keyboard_connected_to_nothing.lua");
    dawesome(home, &current, &["play", scene.to_str().unwrap()]);
    assert_eq!(diagnostic_kinds(home), ["keyboard_unconnected"]);
}
/// Opening the editor prints nothing; the log says which editor opened.
#[test]
fn edit_that_succeeds_prints_nothing_to_stderr() {
    let temp = scratch("edit-quiet");
    let home = temp.path();
    let current = format!("return {{ version = \"{}\" }}", dawesome::release::VERSION);
    let (ok, _, err) = dawesome(home, &current, &["edit", "instrument/morph"]);
    assert!(ok, "{err}");
    assert_eq!(err, "");
    let opened = log_entries(home).into_iter().any(|entry| {
        entry.target.as_deref() == Some("edit") && entry.fields.contains_key("editor")
    });
    assert!(opened);
}

/// `check` finds a path in the home folder as `edit` does, and a missing
/// one is the no-file diagnostic, never an I/O error.
#[test]
fn check_resolves_a_home_path() {
    let temp = scratch("check-home-path");
    let home = temp.path();
    let current = format!("return {{ version = \"{}\" }}", dawesome::release::VERSION);
    let (_, out, err) = dawesome(home, &current, &["check", "scene/lick", "--json"]);
    serde_json::from_str::<Check>(&out).expect(&err);
    let (ok, _, _) = dawesome(home, &current, &["check", "scene/nothing"]);
    assert!(!ok);
    assert_eq!(diagnostic_kinds(home), ["no_home_file"]);
}

/// `edit --sync` adds every missing stock file and lists it.
#[test]
fn sync_adds_missing_stock_files() {
    let temp = scratch("sync-stock");
    let home = temp.path();
    let current = format!("return {{ version = \"{}\" }}", dawesome::release::VERSION);
    dawesome(home, &current, &["version"]);
    let dir = home.join("data").join("dawesome");
    std::fs::remove_file(dir.join("wave/sine.lua")).unwrap();
    let (ok, out, err) = dawesome_in(home, None, &["edit", "--sync", "--json"]);
    assert!(ok, "{err}");
    let synced: Custom = serde_json::from_str(&out).expect(&out);
    assert_eq!(files(&synced, FileAction::Added), ["wave/sine.lua"]);
    assert!(dir.join("wave/sine.lua").is_file());
}

/// `edit --sync` leaves a settings.lua it would lose keys from as it is,
/// and fails with one diagnostic per key, at its line.
#[test]
fn sync_keeps_settings_it_would_drop_keys_from() {
    let temp = scratch("sync-dropped");
    let home = temp.path();
    let old = "return {\n\tversion = \"0.0.1\",\n\tqueue = 512,\n}\n";
    dawesome(home, old, &["version"]);
    let settings = home.join("data/dawesome/settings.lua");
    std::fs::write(&settings, old).unwrap();
    let (ok, _, _) = dawesome_in(home, None, &["edit", "--sync"]);
    assert!(!ok);
    assert_eq!(std::fs::read_to_string(&settings).unwrap(), old);
    let dropped: Vec<_> = log_entries(home)
        .into_iter()
        .filter(|entry| {
            entry.fields.get("kind").and_then(|k| k.as_str()) == Some("setting_dropped")
        })
        .map(|entry| (entry.fields["key"].clone(), entry.fields["line"].clone()))
        .collect();
    assert_eq!(
        dropped,
        [(serde_json::json!("queue"), serde_json::json!(3))]
    );
}

/// An out-of-date settings.lua and a missing stock file each warn in
/// `check`, until `edit --sync`.
#[test]
fn sync_clears_drift_warnings() {
    let temp = scratch("sync-drift");
    let home = temp.path();
    dawesome(home, "return { version = \"0.0.1\" }", &["version"]);
    let dir = home.join("data").join("dawesome");
    std::fs::remove_file(dir.join("slope/linear.lua")).unwrap();
    let scene = home.join("drift.lua");
    std::fs::write(&scene, "local e = daw.envelope({})\nreturn daw.scene({})\n").unwrap();
    let scene = scene.to_str().unwrap();
    let log = home.join("state/dawesome/log.jsonl");
    let drift = |home: &Path| {
        let entries = log_entries(home);
        let outdated = entries
            .iter()
            .filter(|entry| entry.fields.get("kind").and_then(|k| k.as_str()) == Some("outdated"))
            .filter_map(|entry| entry.fields.get("missing")?.as_u64())
            .collect::<Vec<_>>();
        let fallbacks = entries
            .iter()
            .filter(|entry| entry.target.as_deref() == Some("home"))
            .filter_map(|entry| Some(entry.fields.get("why")?.as_str()?.to_string()))
            .count();
        (outdated, fallbacks)
    };

    dawesome_in(home, None, &["check", scene]);
    let (outdated, fallbacks) = drift(home);
    assert_eq!(outdated.len(), 1);
    assert!(outdated[0] > 0);
    assert_eq!(fallbacks, 1);

    let (ok, _, err) = dawesome_in(home, None, &["edit", "--sync"]);
    assert!(ok, "{err}");
    std::fs::remove_file(&log).unwrap();
    dawesome_in(home, None, &["check", scene]);
    assert_eq!(drift(home), (Vec::new(), 0));
}

/// `check` prints nothing on success; `--report` prints the report, and
/// `--json` and `--toml` its data.
#[test]
fn check_is_silent_unless_asked_for_its_report() {
    let temp = scratch("check-silent");
    let home = temp.path();
    let current = format!("return {{ version = \"{}\" }}", dawesome::release::VERSION);
    let (ok, out, err) = dawesome(home, &current, &["check", "lick"]);
    assert!(ok, "{err}");
    assert_eq!(out, "");
    let (ok, out, _) = dawesome(home, &current, &["check", "lick", "--report"]);
    assert!(ok);
    assert!(!out.is_empty());
    let (ok, out, _) = dawesome(home, &current, &["check", "lick", "--json"]);
    assert!(ok);
    let check: Check = serde_json::from_str(&out).expect(&out);
    assert!(check.ok);
}

/// `check` logs one `checked` event when it finishes, after its
/// diagnostics, with their counts.
#[test]
fn check_logs_its_finish_after_its_diagnostics() {
    let temp = scratch("checked");
    let home = temp.path();
    let current = format!("return {{ version = \"{}\" }}", dawesome::release::VERSION);
    let (ok, _, _) = dawesome(home, &current, &["check", "scene/nothing"]);
    assert!(!ok);
    let entries = log_entries(home);
    let at = |target: &str| {
        entries
            .iter()
            .position(|e| e.target.as_deref() == Some(target))
    };
    let (diagnostic, checked) = (at("diagnostic").unwrap(), at("check").unwrap());
    assert!(diagnostic < checked);
    let fields = &entries[checked].fields;
    assert_eq!(fields["errors"], 1);
    assert_eq!(fields["warnings"], 0);
    assert!(fields["check_ms"].as_f64().is_some());
}

/// `check` with no path checks every file in the home folder, each up to
/// its first error, and fails when any file has one.
#[test]
fn check_with_no_path_checks_every_file() {
    let temp = scratch("check-all");
    let home = temp.path();
    let current = format!("return {{ version = \"{}\" }}", dawesome::release::VERSION);
    let (ok, out, err) = dawesome(home, &current, &["check"]);
    assert!(ok, "{err}");
    assert_eq!((out.as_str(), err.as_str()), ("", ""));

    let dir = home.join("data/dawesome");
    std::fs::write(dir.join("instrument/wrong.lua"), "return daw.wave.sine\n").unwrap();
    std::fs::write(dir.join("effect/broken.lua"), "return nil + 1\n").unwrap();
    std::fs::write(
        dir.join("wave/ramp.lua"),
        "return function(t) return 2 * t - 1 end\n",
    )
    .unwrap();
    std::fs::remove_file(home.join("state/dawesome/log.jsonl")).unwrap();
    let (ok, _, _) = dawesome_in(home, None, &["check"]);
    assert!(!ok);
    let kinds = diagnostic_kinds(home);
    for kind in ["file_kind", "runtime", "seam"] {
        assert!(kinds.iter().any(|k| k == kind), "{kind}: {kinds:?}");
    }
    let lua = |folder: &str| {
        std::fs::read_dir(dir.join(folder))
            .unwrap()
            .flatten()
            .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "lua"))
            .count()
    };
    let files: usize = ["scene"]
        .into_iter()
        .chain(dawesome::script::home::FOLDERS)
        .map(lua)
        .sum();
    let checked = log_entries(home)
        .into_iter()
        .filter(|entry| entry.target.as_deref() == Some("check"))
        .count();
    assert_eq!(checked, files);
}

/// `check FOLDER` checks each file of it as that folder's kind; an error
/// fails it, and a warning only with --strict.
#[test]
fn check_of_a_folder_checks_each_file() {
    let temp = scratch("check-folder");
    let home = temp.path();
    let current = format!("return {{ version = \"{}\" }}", dawesome::release::VERSION);
    dawesome(home, &current, &["version"]);
    let wave = home.join("data/dawesome/wave");
    std::fs::write(
        wave.join("ramp.lua"),
        "return function(t) return 2 * t - 1 end\n",
    )
    .unwrap();
    let (ok, out, err) = dawesome_in(home, None, &["check", "wave", "--json"]);
    assert!(ok, "{err}");
    let (ok, _, _) = dawesome_in(home, None, &["check", "wave", "--strict"]);
    assert!(!ok, "the warning fails check --strict");
    let checks: Checks = serde_json::from_str(&out).expect(&out);
    let count = std::fs::read_dir(&wave)
        .unwrap()
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "lua"))
        .count();
    assert_eq!(checks.checks.len(), count);
    assert_eq!(checks.checks.iter().filter(|check| !check.ok).count(), 1);

    std::fs::write(wave.join("wrong.lua"), "return 1\n").unwrap();
    let (ok, _, _) = dawesome_in(home, None, &["check", wave.to_str().unwrap()]);
    assert!(!ok);
}

/// An out-of-date settings.lua is one of `check`'s warnings: counted in
/// its finish.
#[test]
fn check_counts_an_outdated_settings_among_its_warnings() {
    let temp = scratch("check-outdated");
    let home = temp.path();
    dawesome(home, "return { version = \"0.0.1\" }", &["version"]);
    dawesome_in(home, None, &["check", "lick"]);
    let entries = log_entries(home);
    let checked = entries
        .iter()
        .find(|e| e.target.as_deref() == Some("check"))
        .expect("checked");
    assert_eq!(checked.fields["warnings"], 1);
}

/// A settings.lua sync cannot rewrite is a warning; sync still succeeds.
#[test]
fn sync_warns_of_settings_it_cannot_rewrite() {
    let temp = scratch("sync-refused");
    let home = temp.path();
    let source = "return { version = '0.0.1', buffer = { size = 'big' } }\n";
    dawesome(home, source, &["version"]);
    let (ok, _, err) = dawesome_in(home, None, &["edit", "--sync"]);
    assert!(ok, "{err}");
    assert_eq!(diagnostic_kinds(home), ["settings_not_rewritten"]);
    assert!(!home.join("data/dawesome/settings.lua.bak").exists());
}

/// A Lua error in settings.lua is drawn short and logged in full.
#[test]
fn a_refusal_logs_the_cause_in_full() {
    let temp = scratch("sync-boom");
    let home = temp.path();
    dawesome(
        home,
        "error('boom') return { version = '0.0.1' }\n",
        &["version"],
    );
    let (ok, _, err) = dawesome_in(home, None, &["edit", "--sync"]);
    assert!(ok, "{err}");
    let entries = log_entries(home);
    let refused = entries
        .iter()
        .find(|e| e.fields.get("kind").and_then(|k| k.as_str()) == Some("settings_not_rewritten"))
        .expect("refused");
    assert_ne!(refused.fields["reason"], refused.fields["cause"]);
}

/// A rewrite says so on stderr, as a diagnostic, and keeps the old file.
#[test]
fn sync_tells_of_a_rewrite() {
    let temp = scratch("sync-rewrote");
    let home = temp.path();
    let source = "return { version = '0.0.1', buffer = { size = 128 } }";
    dawesome(home, source, &["version"]);
    let (ok, _, err) = dawesome_in(home, None, &["edit", "--sync"]);
    assert!(ok, "{err}");
    assert_eq!(diagnostic_kinds(home), ["settings_rewritten"]);
    assert_eq!(
        std::fs::read_to_string(home.join("data/dawesome/settings.lua.bak")).unwrap(),
        source
    );
}

/// `edit --sync -n` lists what it would change and writes nothing.
#[test]
fn a_sync_dry_run_writes_nothing() {
    let temp = scratch("sync-dry");
    let home = temp.path();
    let source = "return { version = '0.0.1', buffer = { size = 128 } }";
    dawesome(home, source, &["version"]);
    let dir = home.join("data").join("dawesome");
    std::fs::remove_file(dir.join("wave/sine.lua")).unwrap();
    let (ok, out, err) = dawesome_in(home, None, &["edit", "--sync", "-n", "--json"]);
    assert!(ok, "{err}");
    let plan: SyncPlan = serde_json::from_str(&out).expect(&out);
    let paths: Vec<&str> = plan.files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(paths, ["wave/sine.lua", "settings.lua"]);
    assert!(!plan.options.is_empty());
    assert!(!dir.join("wave/sine.lua").exists());
    assert_eq!(
        std::fs::read_to_string(dir.join("settings.lua")).unwrap(),
        source
    );
}

/// With -v, each diagnostic reaches stderr once, drawn: neither its own log
/// event nor a `daw.log` warning's shows as a log line too.
#[test]
fn verbose_check_draws_each_diagnostic_once() {
    let temp = scratch("verbose-once");
    let home = temp.path();
    let current = format!("return {{ version = \"{}\" }}", dawesome::release::VERSION);
    let scene = home.join("once.lua");
    std::fs::write(
        &scene,
        "daw.log.warn(\"loud\", { hz = 1 })\nlocal keys = daw.input.keyboard()\nreturn daw.scene({ input = { keys } })\n",
    )
    .unwrap();
    let (_, _, err) = dawesome(home, &current, &["-v", "check", scene.to_str().unwrap()]);
    let logged: Vec<&str> = err
        .lines()
        .filter(|line| {
            line.starts_with(" INFO") || line.starts_with(" WARN") || line.starts_with("DEBUG")
        })
        .collect();
    assert!(!logged.is_empty(), "-v shows log events: {err}");
    assert!(
        logged
            .iter()
            .all(|line| !line.contains(" kind=") && !line.contains(" at=")),
        "{err}"
    );
    let heads = err.lines().filter(|line| line.starts_with("  ⚠")).count();
    assert_eq!(heads, diagnostic_kinds(home).len() + 1, "{err}");
}

/// Under --strict, every warning `check` draws fails it: an outdated
/// settings.lua and a stock fallback as much as a scene's own. Without it,
/// they pass.
#[test]
fn check_strict_fails_on_every_warning_it_draws() {
    let temp = scratch("check-strict");
    let home = temp.path();
    let outdated = "return { version = \"0.0.1\" }";
    assert_eq!(code(home, outdated, &["check", "lick"]), Some(0));
    assert_eq!(
        code(home, outdated, &["check", "lick", "--strict"]),
        Some(1)
    );
    assert_eq!(code(home, outdated, &["check", "--strict"]), Some(1));

    let current = format!("return {{ version = \"{}\" }}", dawesome::release::VERSION);
    assert_eq!(
        code(home, &current, &["check", "lick", "--strict"]),
        Some(0)
    );
    std::fs::remove_file(home.join("data/dawesome/envelope/gate.lua")).unwrap();
    assert_eq!(code(home, &current, &["check", "lick"]), Some(0));
    assert_eq!(
        code(home, &current, &["check", "lick", "--strict"]),
        Some(1)
    );
}
