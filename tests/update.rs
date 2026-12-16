//! `update` against the live GitHub releases. `cargo test` skips them;
//! `mise run test:update` runs them, and `mise run tests` runs everything.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

/// The `update --json` result on stdout, after asserting it succeeded.
fn outcome(out: &Output) -> serde_json::Value {
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    serde_json::from_str(&stdout).expect(&stdout)
}

fn canonical(path: &Path) -> serde_json::Value {
    serde_json::json!(fs::canonicalize(path).expect("canonical path"))
}

/// `update --dry-run` end to end against the live release page: HTTPS, the
/// release list, the sha256 digest, and the unpack, replacing nothing.
#[test]
#[ignore = "network: GitHub releases"]
fn update_dry_run() {
    let exe = env!("CARGO_BIN_EXE_synth");
    let out = Command::new(exe)
        .args(["update", "--dry-run", "--json"])
        .output()
        .expect("run synth update --dry-run");
    let checked = outcome(&out);
    assert_eq!(checked["outcome"], "verified");
    assert_eq!(checked["path"], canonical(Path::new(exe)));
}

/// `update --dev` from an installed copy with a home folder written:
/// the copy is replaced while it runs, and the new binary syncs its
/// `.meta.lua`.
#[test]
#[ignore = "network: GitHub releases"]
fn update_replaces_itself() {
    let temp = tempfile::Builder::new()
        .prefix("synth-update-")
        .tempdir()
        .expect("scratch folder");
    let dir = temp.path();
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).expect("create bin");
    let exe = bin.join(format!("synth{}", std::env::consts::EXE_SUFFIX));
    fs::copy(env!("CARGO_BIN_EXE_synth"), &exe).expect("copy synth");
    let synth = |args: &[&str]| {
        Command::new(&exe)
            .args(args)
            .env(synth::env::XDG_CONFIG_HOME, dir.join("config"))
            .env(synth::env::XDG_DATA_HOME, dir.join("data"))
            .env(synth::env::XDG_STATE_HOME, dir.join("state"))
            .env_remove(synth::env::SYNTH_HOME)
            .output()
            .expect("run synth")
    };

    let wrote = synth(&["edit", "--sync"]);
    assert!(
        wrote.status.success(),
        "{}",
        String::from_utf8_lossy(&wrote.stderr)
    );

    // a dev build's version carries +sha, so it is never this build's;
    // the new binary syncs the home folder, or a build from before
    // `edit` fails to, and the update still succeeds
    let installed = outcome(&synth(&["update", "--dev", "--json"]));
    let sync: synth::update::Sync =
        serde_json::from_value(installed["sync"].clone()).expect("a sync ran");
    assert!(
        matches!(
            sync,
            synth::update::Sync::Synced | synth::update::Sync::Failed { .. }
        ),
        "{sync:?}"
    );
    assert_eq!(installed["outcome"], "installed");
    assert_ne!(installed["from"], installed["to"]);
    assert_eq!(installed["path"], canonical(&exe));
}
