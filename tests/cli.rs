use std::path::Path;
use std::process::{Command, Output};
use std::time::Duration;

/// Runs a binary this test just copied. Linux ETXTBSY race: a fork from
/// another test thread can hold the copy's write fd until it execs, so a
/// busy file is retried a few times; any other error fails at once.
fn output(command: &mut Command) -> Output {
    for _ in 0..4 {
        match command.output() {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                std::thread::sleep(Duration::from_millis(50));
            }
            out => return out.expect("run synth"),
        }
    }
    command.output().expect("run synth")
}

/// `--version` and `version` print one line a script can split on the space.
#[test]
fn version() {
    let expected = format!("synth {}\n", synth::release::VERSION);
    let state = scratch("version");
    for arg in ["--version", "version"] {
        let out = Command::new(env!("CARGO_BIN_EXE_synth"))
            .arg(arg)
            // every command records to the log
            .env(synth::env::XDG_STATE_HOME, state.path())
            .env_remove(synth::env::SYNTH_HOME)
            .output()
            .expect("run synth");
        assert!(out.status.success(), "{arg}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{arg}");
    }
}

/// `install` copies the running binary to `XDG_BIN_HOME` and adds it to
/// PATH, and the installed copy's `uninstall` removes both. The user
/// PATH has no fake, so Windows skips it.
#[test]
fn install_then_uninstall() {
    let temp = scratch("install");
    let root = temp.path();
    let (src, bin, home) = (root.join("src"), root.join("bin"), root.join("home"));
    std::fs::create_dir_all(&src).unwrap();
    // synth.exe on Windows, which runs nothing without it
    let file = format!("synth{}", std::env::consts::EXE_SUFFIX);
    let exe = src.join(&file);
    std::fs::copy(env!("CARGO_BIN_EXE_synth"), &exe).unwrap();

    let run = |exe: &std::path::Path, args: &[&str]| {
        let out = output(
            Command::new(exe)
                .args(args)
                .env(synth::env::XDG_BIN_HOME, &bin)
                .env(synth::env::HOME, &home)
                .env(synth::env::USERPROFILE, &home)
                .env(synth::env::XDG_CONFIG_HOME, home.join(".config"))
                .env(synth::env::XDG_STATE_HOME, home.join(".local/state"))
                .env_remove(synth::env::SYNTH_HOME)
                .env(synth::env::SHELL, "/bin/zsh"),
        );
        assert!(
            out.status.success(),
            "{args:?} {}: {}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    };

    let zshrc = home.join(".zshenv");
    let before = "alias l=ls\n";
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(&zshrc, before).unwrap();
    let install: &[&str] = match cfg!(windows) {
        true => &["install", "--no-modify-path"],
        false => &["install"],
    };

    let json = |out: String| -> serde_json::Value { serde_json::from_str(&out).expect(&out) };
    let install = [install, &["--json"]].concat();

    let installed = bin.join(&file);
    let first = json(run(&exe, &install));
    assert_eq!(first["path"], installed.to_str().unwrap());
    assert!(installed.exists());
    assert_eq!(first["on_path"], false);
    if cfg!(windows) {
        assert!(first["fix"].is_string(), "{first}");
    } else {
        assert!(first["added_to"].is_string(), "{first}");
        let profile = std::fs::read_to_string(&zshrc).unwrap();
        assert!(profile.starts_with(before) && profile.len() > before.len());
    }
    let again = json(run(&installed, &install));
    assert_eq!(again["path"], installed.to_str().unwrap());
    assert!(
        again["added_to"].is_null() && again["fix"].is_null(),
        "{again}"
    );
    // a full path off PATH
    assert_eq!(again["launch"], format!("{}/synth tui", bin.display()));
    let removed = json(run(&installed, &["uninstall", "--json"]));
    assert_eq!(removed["binary"], installed.to_str().unwrap());
    assert_eq!(removed["unpath"].is_object(), !cfg!(windows), "{removed}");
    assert_eq!(std::fs::read_to_string(&zshrc).unwrap(), before);
    assert!(!installed.exists());
    assert!(exe.exists(), "uninstall removes only the binary it runs as");
}

/// `uninstall --purge` removes nothing when no one can answer, and the
/// binary and each folder with `--yes`, the home folder `SYNTH_HOME`
/// moved included. Every folder is under a fake HOME.
#[test]
fn uninstall_purge() {
    let temp = scratch("purge");
    let root = temp.path();
    let (bin, home) = (root.join("bin"), root.join("home"));
    let file = format!("synth{}", std::env::consts::EXE_SUFFIX);
    let exe = bin.join(&file);
    let base = |name: &str| home.join(name);
    let folders: Vec<_> = ["data", "state", "config"]
        .iter()
        .map(|name| base(name).join("synth"))
        .collect();
    let moved = base("music");

    let run = |args: &[&str]| {
        std::fs::create_dir_all(&bin).unwrap();
        // a new file each run: macOS kills a binary rewritten in place
        // after it ran, as its cached code signature no longer matches
        let _ = std::fs::remove_file(&exe);
        std::fs::copy(env!("CARGO_BIN_EXE_synth"), &exe).unwrap();
        let out = output(
            Command::new(&exe)
                .args(args)
                .stdin(std::process::Stdio::null())
                .env(synth::env::XDG_BIN_HOME, &bin)
                .env(synth::env::HOME, &home)
                .env(synth::env::USERPROFILE, &home)
                .env(synth::env::APPDATA, base("appdata"))
                .env(synth::env::XDG_CONFIG_HOME, base("config"))
                .env(synth::env::XDG_DATA_HOME, base("data"))
                .env(synth::env::XDG_STATE_HOME, base("state"))
                .env(synth::env::SYNTH_HOME, &moved)
                .env(synth::env::SHELL, "/bin/zsh"),
        );
        assert!(
            out.status.success(),
            "{args:?} {}: {}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    };

    for folder in &folders[..2] {
        std::fs::create_dir_all(folder.join("custom")).unwrap();
        std::fs::write(folder.join("custom").join("mine.lua"), "return {}").unwrap();
    }
    std::fs::create_dir_all(&moved).unwrap();
    std::fs::write(moved.join("settings.lua"), "return {}").unwrap();
    let kept = run(&["uninstall", "--purge", "--json"]);
    let kept: serde_json::Value = serde_json::from_str(&kept).expect(&kept);
    assert_eq!(kept["binary"], serde_json::Value::Null);
    assert_eq!(kept["folders"], serde_json::json!([]));
    assert!(exe.exists(), "no terminal keeps the binary");
    assert!(folders[..2].iter().all(|folder| folder.exists()));
    assert!(moved.exists());

    let purged = run(&["uninstall", "--purge", "--yes", "--json"]);
    let purged: serde_json::Value = serde_json::from_str(&purged).expect(&purged);
    assert!(!exe.exists());
    let removed: Vec<std::path::PathBuf> =
        serde_json::from_value(purged["folders"].clone()).unwrap();
    for folder in folders[..2].iter().chain([&moved]) {
        assert!(!folder.exists());
        assert!(removed.contains(folder), "{purged}");
    }
    assert!(
        !removed.contains(&folders[2]),
        "missing is silent: {purged}"
    );
}

/// A command's stdout and stderr, run with `home` as every XDG folder
/// and `settings` as settings.lua in the default home folder, which synth
/// creates first, never at a terminal.
fn synth(home: &Path, settings: &str, args: &[&str]) -> (bool, String, String) {
    let dir = home.join("data").join("synth");
    if !dir.exists() {
        // synth writes the stock files only into a folder it creates
        let (ok, _, err) = synth_in(home, None, &["edit", "--sync"]);
        assert!(ok, "{err}");
    }
    std::fs::write(dir.join("settings.lua"), settings).unwrap();
    synth_in(home, None, args)
}

/// A command's stdout and stderr, as for [`synth`], with `SYNTH_HOME` at
/// `custom` when given; nothing is written first.
fn synth_in(home: &Path, custom: Option<&Path>, args: &[&str]) -> (bool, String, String) {
    let out = run_in(home, custom, args);
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// The exit code of a command run as for [`synth`].
fn code(home: &Path, settings: &str, args: &[&str]) -> Option<i32> {
    synth(home, settings, &["version"]);
    run_in(home, None, args).status.code()
}

/// The exit code clap gives a usage error.
const USAGE: Option<i32> = Some(2);

fn run_in(home: &Path, custom: Option<&Path>, args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_synth"));
    match custom {
        Some(custom) => command.env(synth::env::SYNTH_HOME, custom),
        None => command.env_remove(synth::env::SYNTH_HOME),
    };
    command
        .args(args)
        .stdin(std::process::Stdio::null())
        .env(synth::env::HOME, home)
        .env(synth::env::APPDATA, home.join("appdata"))
        .env(synth::env::XDG_CONFIG_HOME, home.join("config"))
        .env(synth::env::XDG_DATA_HOME, home.join("data"))
        .env(synth::env::XDG_STATE_HOME, home.join("state"))
        .env(synth::env::VISUAL, "true")
        .env_remove(synth::env::RUST_LOG)
        .output()
        .expect("run synth")
}

/// Named `synth-cli-{name}-*` so leftovers from a killed run stay
/// recognisable.
fn scratch(name: &str) -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix(&format!("synth-cli-{name}-"))
        .tempdir()
        .unwrap()
}

/// Each command's `--json` and `--toml` parse, and its pretty output is
/// what people read; prompts and notices never reach stdout.
#[test]
fn every_command_prints_each_format() {
    let temp = scratch("formats");
    let home = temp.path();
    let current = format!("return {{ version = \"{}\" }}", synth::release::VERSION);
    // a home folder of its own, whose stock lick scene `check` writes first
    let moved = home.join("moved");
    let moved = Some(moved.as_path());
    let commands: [(Option<&Path>, &[&str]); 6] = [
        (None, &["version"]),
        (moved, &["check", "lick"]),
        (None, &["edit", "--path"]),
        (None, &["edit", "settings", "--path"]),
        (None, &["edit", "--sync"]),
        (None, &["edit", "settings"]),
    ];
    for (custom, args) in commands {
        let run = |args: &[&str]| match custom {
            Some(_) => synth_in(home, custom, args),
            None => synth(home, &current, args),
        };
        let (ok, pretty, err) = run(args);
        assert!(ok, "{args:?}: {err}");
        assert!(serde_json::from_str::<serde_json::Value>(&pretty).is_err());
        let json: Vec<_> = [args, &["--json"]].concat();
        let (ok, out, err) = run(&json);
        assert!(ok, "{json:?}: {err}");
        serde_json::from_str::<serde_json::Value>(&out)
            .unwrap_or_else(|e| panic!("{json:?} {e}: {out}"));
        let toml: Vec<_> = [&["--toml"], args].concat();
        let (ok, out, err) = run(&toml);
        assert!(ok, "{toml:?}: {err}");
        out.parse::<toml::Table>()
            .unwrap_or_else(|e| panic!("{toml:?} {e}: {out}"));
    }

    let (_, out, _) = synth_in(home, moved, &["check", "lick"]);
    assert!(!out.contains('\x1b'), "colour off a terminal: {out}");
    let (_, out, _) = synth_in(home, moved, &["check", "lick", "--json"]);
    let check: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(check["ok"], true);
    let (_, out, _) = synth(home, &current, &["--json", "version"]);
    let version: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(version["version"], synth::release::VERSION);

    // without a terminal to ask, `edit settings` leaves an old file alone
    let old = "return { version = \"0.20.0\" }";
    let rebuilt = |edit: &toml::Table| {
        edit["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|file| file["path"].as_str() == Some("settings.lua"))
    };
    let (ok, out, err) = synth(home, old, &["edit", "settings", "--toml"]);
    assert!(ok, "{err}");
    let edit: toml::Table = out.parse().expect(&out);
    assert!(!rebuilt(&edit), "{out}");
    assert!(edit["settings"]["file"].as_str().is_some(), "{out}");
    let (ok, out, err) = synth(home, old, &["edit", "settings", "--yes", "--toml"]);
    assert!(ok, "{err}");
    let edit: toml::Table = out.parse().expect(&out);
    assert!(rebuilt(&edit), "{out}");
}

/// `--json` and `--toml` exclude each other, before or after the command;
/// `tui`, which has no result, accepts either and ignores it.
#[test]
fn format_flags() {
    let temp = scratch("flags");
    let home = temp.path();
    let config = format!("return {{ version = \"{}\" }}", synth::release::VERSION);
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
    let (ok, out, err) = synth(home, &config, &["-v", "version", "--json"]);
    assert!(ok, "{err}");
    serde_json::from_str::<serde_json::Value>(&out).expect(&out);
    let (ok, out, err) = synth(home, &config, &["--toml", "--log-level", "warn", "version"]);
    assert!(ok, "{err}");
    out.parse::<toml::Table>().expect(&out);
}

/// `log` writes JSON lines, oldest first, to report.jsonl beside the log
/// and prints its path; `--out` names another file, or `-` for stdout,
/// in the same shape; `--json` changes nothing.
#[test]
fn log_writes_a_report() {
    let temp = scratch("log-report");
    let home = temp.path();
    let state = home.join("state").join("synth");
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
        let (ok, out, err) = synth_in(home, None, &[&only[..], more].concat());
        assert!(ok, "{more:?}: {err}");
        out
    };
    let messages = |json: &str| -> Vec<String> {
        json.lines()
            .map(|line| serde_json::from_str::<serde_json::Value>(line).expect(line))
            .map(|entry| entry["message"].as_str().unwrap().to_string())
            .collect()
    };

    let report = state.join("report.jsonl");
    assert_eq!(log(&[]), format!("{}\n", report.display()));
    let json = std::fs::read_to_string(&report).unwrap();
    assert_eq!(messages(&json), ["first", "second"]);
    let first: serde_json::Value = serde_json::from_str(json.lines().next().unwrap()).unwrap();
    assert_eq!(first["time"], "2026-12-15T10:00:00.000000Z");
    assert_eq!(first["source"], "synth");
    assert_eq!(first["fields"]["frames"], 64);

    let elsewhere = home.join("bug.jsonl");
    let path = elsewhere.to_str().unwrap();
    assert_eq!(log(&["--out", path]), format!("{path}\n"));
    assert_eq!(std::fs::read_to_string(&elsewhere).unwrap(), json);

    let stdout = log(&["--out", "-"]);
    assert_eq!(stdout, json, "one shape everywhere");
    assert_eq!(log(&["--out", "-", "--json"]), json);
    let toml: toml::Table = log(&["--out", "-", "--toml"]).parse().unwrap();
    assert_eq!(toml["event"].as_array().unwrap().len(), 2);
}

/// A warning is in `check --json`'s result and fails `check`; pretty draws
/// it on stderr.
#[test]
fn check_warnings_are_data() {
    let temp = scratch("warnings");
    let home = temp.path();
    let config = format!("return {{ version = \"{}\" }}", synth::release::VERSION);
    let scene = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/lua/warn/log_warn_at_the_callers_line.lua");
    let scene = scene.to_str().unwrap();
    let (ok, _, err) = synth(home, &config, &["check", scene]);
    assert!(!ok, "a warning fails check");
    assert!(!err.is_empty());
    let (ok, out, _) = synth(home, &config, &["check", scene, "--json"]);
    assert!(!ok);
    let check: serde_json::Value = serde_json::from_str(&out).expect(&out);
    assert_eq!(check["ok"], false);
    assert_eq!(check["diagnostics"][0]["severity"], "warn");
    assert_eq!(check["diagnostics"][0]["message"], "cutoff");
    assert_eq!(check["diagnostics"][0]["fields"]["hz"], 800);
}

/// `synth check` on the verbose case scene, with a fake home; its stdout,
/// and the log it recorded.
fn checked(home: &std::path::Path, args: &[&str]) -> (String, String) {
    let state = home.join(".local/state");
    let _ = std::fs::remove_dir_all(&state);
    let out = Command::new(env!("CARGO_BIN_EXE_synth"))
        .args(args)
        .env(synth::env::HOME, home)
        .env(synth::env::XDG_CONFIG_HOME, home.join(".config"))
        .env(synth::env::XDG_DATA_HOME, home.join(".local/share"))
        .env(synth::env::XDG_STATE_HOME, &state)
        .env_remove(synth::env::SYNTH_HOME)
        .env_remove(synth::env::RUST_LOG)
        .output()
        .expect("run synth");
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let log = std::fs::read_to_string(state.join("synth/log.jsonl")).unwrap_or_default();
    (String::from_utf8_lossy(&out.stdout).into_owned(), log)
}

const VERBOSE: &str = "tests/lua/cases/check_shows_debug_only_when_verbose.lua";

/// `check` shows info, and debug only with `-v`, given before or after
/// the command; neither fails it.
#[test]
fn check_shows_debug_only_when_verbose() {
    let temp = scratch("verbose");
    let home = temp.path();
    let (quiet, _) = checked(home, &["check", VERBOSE]);
    // the scene logs one debug line, which only `-v` adds
    for args in [["check", "-v", VERBOSE], ["-v", "check", VERBOSE]] {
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
    let (_, log) = checked(home, &["check", VERBOSE]);
    assert_eq!(scene_levels(&log), ["INFO", "DEBUG"], "{log}");
    let (_, log) = checked(home, &["--log-level", "info", "check", VERBOSE]);
    assert_eq!(scene_levels(&log), ["INFO"], "{log}");
}

/// The level of each line the scene logged, in order.
fn scene_levels(log: &str) -> Vec<String> {
    log.lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).expect(line))
        .filter(|entry| entry["target"] == "script")
        .map(|entry| entry["level"].as_str().unwrap().to_string())
        .collect()
}

/// `edit` lists each file by its path in the folder and what it did.
#[test]
fn edit_lists_files_under_the_folder() {
    let temp = scratch("custom-list");
    let home = temp.path();
    let synced = || {
        let (ok, out, err) = synth_in(home, None, &["edit", "--sync", "--json"]);
        assert!(ok, "{err}");
        serde_json::from_str::<serde_json::Value>(&out).expect(&out)
    };
    let edit = synced();
    let added = files(&edit, "added");
    for path in ["scenes/lick.lua", "waves/sine.lua", "settings.lua"] {
        assert!(added.contains(&path), "{edit}");
    }
    assert!(
        !added
            .iter()
            .any(|path| path.starts_with("devices/") && *path != "devices/README.md"),
        "only a session writes devices: {edit}"
    );
    assert_eq!(edit["luarc"]["action"], "wrote", "{edit}");
    // the folder as the user would type it: `~` for HOME, off Windows
    let location = match cfg!(windows) {
        true => home.join("data").join("synth").display().to_string(),
        false => "~/data/synth".to_string(),
    };
    assert_eq!(edit["location"], location, "{edit}");
    let edit = synced();
    assert_eq!(edit["files"], serde_json::json!([]), "nothing changed");
}

/// The path of each file in `edit`'s result that it gave `action`.
fn files<'a>(edit: &'a serde_json::Value, action: &str) -> Vec<&'a str> {
    edit["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|file| file["action"] == action)
        .map(|file| file["path"].as_str().unwrap())
        .collect()
}

/// `synth_in` with no home override, parsing its `--json` result.
fn edited(home: &Path, args: &[&str]) -> serde_json::Value {
    let args = [args, &["--json"]].concat();
    let (ok, out, err) = synth_in(home, None, &args);
    assert!(ok, "{args:?}: {err}");
    serde_json::from_str(&out).expect(&out)
}

/// `edit --restore` writes back a deleted stock file, keeps a changed one
/// off a terminal until `--yes`, and `doctor` lists what is missing.
#[test]
fn restore_writes_back_stock_files() {
    let temp = scratch("restore");
    let home = temp.path();
    let dir = home.join("data").join("synth");
    let (ok, _, err) = synth_in(home, None, &["edit", "--sync"]);
    assert!(ok, "{err}");
    let triangle = dir.join("waves").join("triangle.lua");
    let stock = std::fs::read_to_string(&triangle).unwrap();
    std::fs::remove_file(&triangle).unwrap();

    let (ok, out, err) = synth_in(home, None, &["doctor", "--json"]);
    assert!(ok, "{err}");
    let doctor: serde_json::Value = serde_json::from_str(&out).expect(&out);
    assert_eq!(doctor["missing"][0]["path"], "waves/triangle.lua");
    assert_eq!(
        doctor["missing"][0]["restore"],
        "synth edit --restore waves/triangle"
    );

    let edit = edited(home, &["edit", "--restore"]);
    assert_eq!(files(&edit, "added"), ["waves/triangle.lua"], "{edit}");
    assert_eq!(std::fs::read_to_string(&triangle).unwrap(), stock);

    std::fs::write(&triangle, "-- mine").unwrap();
    let edit = edited(home, &["edit", "--restore", "waves/triangle"]);
    assert_eq!(files(&edit, "kept"), ["waves/triangle.lua"], "{edit}");
    assert_eq!(std::fs::read_to_string(&triangle).unwrap(), "-- mine");

    let (ok, out, err) = synth_in(
        home,
        None,
        &["edit", "--restore", "waves/triangle", "--yes", "--json"],
    );
    assert!(ok, "{err}");
    let restored: serde_json::Value = serde_json::from_str(&out).expect(&out);
    assert_eq!(restored["files"][0]["action"], "updated");
    assert_eq!(std::fs::read_to_string(&triangle).unwrap(), stock);

    let (ok, _, _) = synth_in(home, None, &["edit", "--restore", "waves/none"]);
    assert!(!ok, "no stock file by that name");
    assert!(!dir.join("waves").join("none.lua").exists());
}

/// `edit` runs the editor in SYNTH_HOME, for the folder and for a named
/// file, whatever folder synth itself was run from.
#[cfg(unix)]
#[test]
fn the_editor_starts_in_synth_home() {
    use std::os::unix::fs::PermissionsExt;
    let temp = scratch("editor-cwd");
    let home = temp.path();
    let dir = home.join("data").join("synth");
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
    for (args, opened) in [
        (&["edit"][..], dir.clone()),
        (&["edit", "lick"][..], dir.join("scenes").join("lick.lua")),
    ] {
        let run = Command::new(env!("CARGO_BIN_EXE_synth"))
            .args(args)
            .current_dir(&elsewhere)
            .stdin(std::process::Stdio::null())
            .env("HOME", home)
            .env("XDG_DATA_HOME", home.join("data"))
            .env("XDG_STATE_HOME", home.join("state"))
            .env("VISUAL", &editor)
            .env("SEEN", &out)
            .env_remove("SYNTH_HOME")
            .env_remove("RUST_LOG")
            .output()
            .expect("run synth");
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
}

/// A folder synth did not create gets no stock file; `doctor` lists what
/// it lacks, and `edit --restore` fetches one.
#[test]
fn an_existing_folder_is_never_written_unasked() {
    let temp = scratch("existing");
    let home = temp.path();
    let dir = home.join("data").join("synth");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("mine.lua"), "return {}").unwrap();
    let edit = edited(home, &["edit", "--sync"]);
    assert!(
        !files(&edit, "added")
            .iter()
            .any(|path| path.starts_with("waves/")),
        "{edit}"
    );
    assert!(!dir.join("waves").exists());

    let (ok, out, err) = synth_in(home, None, &["doctor", "--toml"]);
    assert!(ok, "{err}");
    let doctor: toml::Table = out.parse().expect(&out);
    let missing = doctor["missing"].as_array().unwrap();
    assert!(
        missing
            .iter()
            .any(|file| file["restore"].as_str() == Some("synth edit --restore keyboards/qwerty")),
        "{out}"
    );

    let edit = edited(home, &["edit", "--restore", "keyboards/qwerty"]);
    assert_eq!(files(&edit, "added"), ["keyboards/qwerty.lua"], "{edit}");
    assert!(dir.join("keyboards").join("qwerty.lua").is_file());
    assert!(!dir.join("waves").exists(), "only the file named");
}
