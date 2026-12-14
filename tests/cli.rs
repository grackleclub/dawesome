use std::path::{Path, PathBuf};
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
    for arg in ["--version", "version"] {
        let out = Command::new(env!("CARGO_BIN_EXE_synth"))
            .arg(arg)
            // every command records to the log
            .env(
                "XDG_STATE_HOME",
                std::env::temp_dir().join("synth-cli-version"),
            )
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
    let root = std::env::temp_dir().join(format!("synth-cli-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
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
                .env("XDG_BIN_HOME", &bin)
                .env("HOME", &home)
                .env("USERPROFILE", &home)
                .env("XDG_CONFIG_HOME", home.join(".config"))
                .env("XDG_STATE_HOME", home.join(".local/state"))
                .env("SHELL", "/bin/zsh"),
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

    let installed = bin.join(&file);
    let first = run(&exe, install);
    assert!(first.starts_with("synth installed to"), "{first}");
    assert!(installed.exists());
    if cfg!(windows) {
        assert!(first.contains("To fix, run:"), "{first}");
    } else {
        assert!(first.contains("to $PATH in ~/.zshenv"), "{first}");
        let profile = std::fs::read_to_string(&zshrc).unwrap();
        assert!(profile.starts_with(before) && profile.len() > before.len());
    }
    let again = run(&installed, install);
    assert!(again.starts_with("synth installed to"));
    assert!(!again.contains("$PATH"), "{again}");
    assert!(again.contains("/synth tui"), "full path off PATH: {again}");
    let removed = run(&installed, &["uninstall"]);
    assert!(removed.starts_with("removed"), "{removed}");
    assert_eq!(
        removed.contains("$PATH in ~/.zshenv"),
        !cfg!(windows),
        "{removed}"
    );
    assert_eq!(std::fs::read_to_string(&zshrc).unwrap(), before);
    assert!(!installed.exists());
    assert!(exe.exists(), "uninstall removes only the binary it runs as");

    std::fs::remove_dir_all(&root).unwrap();
}

/// `uninstall --purge` removes nothing when no one can answer, and the
/// binary and each folder with `--yes`. Every folder is under a fake HOME.
#[test]
fn uninstall_purge() {
    let root = std::env::temp_dir().join(format!("synth-cli-purge-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (bin, home) = (root.join("bin"), root.join("home"));
    let file = format!("synth{}", std::env::consts::EXE_SUFFIX);
    let exe = bin.join(&file);
    let base = |name: &str| home.join(name);
    let folders: Vec<_> = ["config", "data", "state", "runtime"]
        .iter()
        .map(|name| base(name).join("synth"))
        .collect();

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
                .env("XDG_BIN_HOME", &bin)
                .env("HOME", &home)
                .env("USERPROFILE", &home)
                .env("APPDATA", base("appdata"))
                .env("XDG_CONFIG_HOME", base("config"))
                .env("XDG_DATA_HOME", base("data"))
                .env("XDG_STATE_HOME", base("state"))
                .env("XDG_RUNTIME_DIR", base("runtime"))
                .env("SHELL", "/bin/zsh"),
        );
        assert!(
            out.status.success(),
            "{args:?} {}: {}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    };

    for folder in &folders[..3] {
        std::fs::create_dir_all(folder.join("custom")).unwrap();
        std::fs::write(folder.join("custom").join("mine.lua"), "return {}").unwrap();
    }
    let kept = run(&["uninstall", "--purge"]);
    assert_eq!(kept, "nothing removed\n");
    let kept = run(&["uninstall", "--purge", "--json"]);
    let kept: serde_json::Value = serde_json::from_str(&kept).expect(&kept);
    assert_eq!(kept["binary"], serde_json::Value::Null);
    assert!(exe.exists(), "no terminal keeps the binary");
    assert!(folders[..3].iter().all(|folder| folder.exists()));

    let purged = run(&["uninstall", "--purge", "--yes"]);
    assert!(!exe.exists());
    for folder in &folders[..3] {
        assert!(!folder.exists());
        assert!(
            purged.contains(&format!("removed {}\n", folder.display())),
            "{purged}"
        );
    }
    assert!(
        !purged.contains(&folders[3].display().to_string()),
        "missing is silent: {purged}"
    );

    std::fs::remove_dir_all(&root).unwrap();
}

/// A command's stdout and stderr, run with `home` as every XDG folder
/// and `config` as config.lua, never at a terminal.
fn synth(home: &Path, config: &str, args: &[&str]) -> (bool, String, String) {
    let dir = home.join("config").join("synth");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("config.lua"), config).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_synth"))
        .args(args)
        .stdin(std::process::Stdio::null())
        .env("HOME", home)
        .env("APPDATA", home.join("appdata"))
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_DATA_HOME", home.join("data"))
        .env("XDG_STATE_HOME", home.join("state"))
        .env("XDG_RUNTIME_DIR", home.join("runtime"))
        .env("VISUAL", "true")
        .env_remove("RUST_LOG")
        .output()
        .expect("run synth");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn scratch(name: &str) -> PathBuf {
    let home = std::env::temp_dir().join(format!("synth-cli-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    home
}

/// Each command's `--json` and `--toml` parse, and its pretty output is
/// what people read; prompts and notices never reach stdout.
#[test]
fn every_command_prints_each_format() {
    let home = scratch("formats");
    let custom = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("lua")
        .join("custom");
    let current = format!("return {{ version = \"{}\" }}", synth::release::VERSION);
    // the repo's custom folder, read and never written, so `check` finds
    // the starters the lick scene uses
    let starters = format!(
        "return {{ version = \"{}\", custom_dir = {:?} }}",
        synth::release::VERSION,
        custom.display().to_string()
    );
    let commands: [(&str, &[&str]); 4] = [
        (&current, &["version"]),
        (&starters, &["check", "lick"]),
        (&current, &["custom", "--path"]),
        (&current, &["custom", "--sync"]),
    ];
    for (config, args) in commands {
        let (ok, pretty, _) = synth(&home, config, args);
        assert!(ok, "{args:?}");
        assert!(serde_json::from_str::<serde_json::Value>(&pretty).is_err());
        let json: Vec<_> = [args, &["--json"]].concat();
        let (ok, out, err) = synth(&home, config, &json);
        assert!(ok, "{json:?}: {err}");
        serde_json::from_str::<serde_json::Value>(&out)
            .unwrap_or_else(|e| panic!("{json:?} {e}: {out}"));
        let toml: Vec<_> = [&["--toml"], args].concat();
        let (ok, out, err) = synth(&home, config, &toml);
        assert!(ok, "{toml:?}: {err}");
        out.parse::<toml::Table>()
            .unwrap_or_else(|e| panic!("{toml:?} {e}: {out}"));
    }

    let (_, out, _) = synth(&home, &starters, &["check", "lick"]);
    assert!(out.ends_with("  ok\n"), "{out}");
    assert!(!out.contains('\x1b'), "colour off a terminal: {out}");
    let (_, out, _) = synth(&home, &current, &["--json", "version"]);
    let version: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(version["version"], synth::release::VERSION);

    // `config` notices an old file on stderr, and without a terminal to
    // ask leaves it alone
    let old = "return { version = \"0.20.0\" }";
    let (ok, out, err) = synth(&home, old, &["config", "--json"]);
    assert!(ok, "{err}");
    assert_eq!(err.matches("config.lua is old").count(), 1, "{err}");
    assert!(
        err.contains("not a terminal, so config.lua is left"),
        "{err}"
    );
    let config: serde_json::Value = serde_json::from_str(&out).expect(&out);
    assert_eq!(config["rebuilt"], false);
    let (ok, out, err) = synth(&home, old, &["config", "--yes", "--toml"]);
    assert!(ok, "{err}");
    let config: toml::Table = out.parse().expect(&out);
    assert_eq!(config["rebuilt"].as_bool(), Some(true));

    std::fs::remove_dir_all(&home).unwrap();
}

/// `--json` and `--toml` exclude each other, before or after the command;
/// `tui`, which has no result, accepts either and ignores it.
#[test]
fn format_flags() {
    let home = scratch("flags");
    let config = format!("return {{ version = \"{}\" }}", synth::release::VERSION);
    let (ok, _, err) = synth(&home, &config, &["--json", "version", "--toml"]);
    assert!(!ok);
    assert!(err.contains("not both"), "{err}");
    // a command with no result ignores them: tui gets as far as its
    // terminal check, which refuses here, as stdin and stdout are not one
    let (ok, _, err) = synth(&home, &config, &["tui", "--toml"]);
    assert!(!ok);
    assert!(err.contains("needs a terminal"), "{err}");
    let (ok, _, err) = synth(&home, &config, &["--pretty", "version"]);
    assert!(!ok, "--pretty is not a flag");
    assert!(err.contains("--pretty"), "{err}");
    // the log flags sit beside them
    let (ok, out, err) = synth(&home, &config, &["-v", "version", "--json"]);
    assert!(ok, "{err}");
    serde_json::from_str::<serde_json::Value>(&out).expect(&out);
    let (ok, out, err) = synth(
        &home,
        &config,
        &["--toml", "--log-level", "warn", "version"],
    );
    assert!(ok, "{err}");
    out.parse::<toml::Table>().expect(&out);
    std::fs::remove_dir_all(&home).unwrap();
}

/// A warning is in `check --json`'s result; pretty draws it on stderr and
/// leaves it out of stdout.
#[test]
fn check_warnings_are_data() {
    let home = scratch("warnings");
    let config = format!("return {{ version = \"{}\" }}", synth::release::VERSION);
    let scene = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/lua/warn/log_warn_at_the_callers_line.lua");
    let scene = scene.to_str().unwrap();
    let (ok, out, err) = synth(&home, &config, &["check", scene]);
    assert!(!ok, "a warning fails check");
    assert!(!out.contains("cutoff"), "{out}");
    assert!(err.contains("cutoff hz=800"), "{err}");
    let (ok, out, _) = synth(&home, &config, &["check", scene, "--json"]);
    assert!(!ok);
    let check: serde_json::Value = serde_json::from_str(&out).expect(&out);
    assert_eq!(check["ok"], false);
    assert_eq!(check["diagnostics"][0]["severity"], "warn");
    assert_eq!(check["diagnostics"][0]["message"], "cutoff");
    assert_eq!(check["diagnostics"][0]["fields"]["hz"], 800);
    std::fs::remove_dir_all(&home).unwrap();
}

/// `synth check` on the verbose case scene, with a fake home; its stdout,
/// and the log it recorded.
fn checked(home: &std::path::Path, args: &[&str]) -> (String, String) {
    let state = home.join(".local/state");
    let _ = std::fs::remove_dir_all(&state);
    let out = Command::new(env!("CARGO_BIN_EXE_synth"))
        .args(args)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("XDG_DATA_HOME", home.join(".local/share"))
        .env("XDG_STATE_HOME", &state)
        .env_remove("RUST_LOG")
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
    let home = std::env::temp_dir().join(format!("synth-cli-verbose-{}", std::process::id()));
    let (quiet, _) = checked(&home, &["check", VERBOSE]);
    assert!(quiet.contains("info  cutoff hz=800"), "{quiet}");
    assert!(!quiet.contains("table"), "{quiet}");
    for args in [["check", "-v", VERBOSE], ["-v", "check", VERBOSE]] {
        let (verbose, _) = checked(&home, &args);
        assert!(verbose.contains("info  cutoff hz=800"), "{verbose}");
        assert!(verbose.contains("debug  table size=2048"), "{verbose}");
    }
}

/// The log records every level on every command, `check` included, unless
/// `--log-level` says otherwise.
#[test]
fn check_records_every_level_unless_told_otherwise() {
    let home = std::env::temp_dir().join(format!("synth-cli-record-{}", std::process::id()));
    let (_, log) = checked(&home, &["check", VERBOSE]);
    assert!(
        log.contains(r#""level":"DEBUG""#) && log.contains(r#""message":"table""#),
        "{log}"
    );
    assert!(log.contains(r#""message":"cutoff""#), "{log}");
    let (_, log) = checked(&home, &["--log-level", "info", "check", VERBOSE]);
    assert!(!log.contains(r#""message":"table""#), "{log}");
    assert!(log.contains(r#""message":"cutoff""#), "{log}");
}

/// `custom` heads its list with the folder, `~` for home off Windows, then a
/// line per file by its path in the folder, verbs aligned.
#[test]
fn custom_lists_files_under_the_folder() {
    let home = scratch("custom-list");
    let config = format!("return {{ version = \"{}\" }}", synth::release::VERSION);
    let (ok, out, err) = synth(&home, &config, &["custom", "--sync"]);
    assert!(ok, "{err}");
    // Windows has no `~`: the folder as given, which is the test's own TEMP
    // form, 8.3 short names included
    let header = match cfg!(windows) {
        true => home
            .join("data")
            .join("synth")
            .join("custom")
            .display()
            .to_string(),
        false => "~/data/synth/custom".to_string(),
    };
    assert_eq!(out.lines().next(), Some(header.as_str()), "{out}");
    assert!(out.contains("\n  added    lick.lua\n"), "{out}");
    assert!(
        out.contains("\n  added    synth/input/connect.lua\n"),
        "{out}"
    );
    assert!(out.ends_with("  added    .luarc.json\n"), "{out}");
    let (ok, out, _) = synth(&home, &config, &["custom", "--sync"]);
    assert!(ok);
    assert_eq!(out, format!("{header}\n"), "nothing changed");
    std::fs::remove_dir_all(&home).unwrap();
}
