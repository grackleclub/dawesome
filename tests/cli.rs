use std::process::Command;

/// `--version` and `version` print one line a script can split on the space.
#[test]
fn version() {
    let expected = format!("synth {}\n", synth::release::VERSION);
    for arg in ["--version", "version"] {
        let out = Command::new(env!("CARGO_BIN_EXE_synth"))
            .arg(arg)
            .output()
            .expect("run synth");
        assert!(out.status.success(), "{arg}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{arg}");
    }
}

/// `install` copies the running binary to `XDG_BIN_HOME` and adds it to
/// PATH, and the installed copy's `uninstall` removes both. A fake home
/// keeps it off real profiles; Windows has no such stand-in for the user
/// PATH, so there install skips it.
#[test]
fn install_then_uninstall() {
    let root = std::env::temp_dir().join(format!("synth-cli-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (src, home) = (root.join("src"), root.join("home"));
    std::fs::create_dir_all(&src).unwrap();
    // through a symlink, as macOS's temp folder is, so PATH spells the
    // folder differently from the resolved binary
    let bin = match cfg!(unix) {
        true => root.join("link").join("bin"),
        false => root.join("bin"),
    };
    #[cfg(unix)]
    {
        std::fs::create_dir_all(root.join("real")).unwrap();
        std::os::unix::fs::symlink(root.join("real"), root.join("link")).unwrap();
    }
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
            .env("SHELL", "/bin/zsh")
            .output()
            .expect("run synth");
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    };

    let zshrc = home.join(".zshrc");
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
        assert!(first.contains("to $PATH in ~/.zshrc"), "{first}");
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
        removed.contains("$PATH in ~/.zshrc"),
        !cfg!(windows),
        "{removed}"
    );
    assert_eq!(std::fs::read_to_string(&zshrc).unwrap(), before);
    assert!(!installed.exists());
    assert!(exe.exists(), "uninstall removes only the binary it runs as");

    std::fs::remove_dir_all(&root).unwrap();
}
