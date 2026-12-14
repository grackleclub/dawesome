use std::process::Command;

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
        let out = Command::new(exe)
            .args(args)
            .env("XDG_BIN_HOME", &bin)
            .env("HOME", &home)
            .env("USERPROFILE", &home)
            .env("XDG_CONFIG_HOME", home.join(".config"))
            .env("XDG_STATE_HOME", home.join(".local/state"))
            .env("SHELL", "/bin/zsh")
            .output()
            .expect("run synth");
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
        let out = Command::new(&exe)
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
            .env("SHELL", "/bin/zsh")
            .output()
            .expect("run synth");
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
    assert!(kept.contains("nothing removed"), "{kept}");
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
