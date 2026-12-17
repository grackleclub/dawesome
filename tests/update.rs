//! `update` against the live GitHub releases and a real self-replace.
//! `cargo test` skips them; `mise run test:update` runs them, and
//! `mise run tests` runs everything.

use std::path::{Path, PathBuf};
use std::process::Command;

use synth::update::{Outcome, Sync, Updated};

/// `exe {args}` in `dir`'s XDG folders; its stdout, once it succeeds.
fn synth(exe: &Path, dir: &Path, args: &[&str]) -> Vec<u8> {
    let out = Command::new(exe)
        .args(args)
        .env(synth::env::XDG_CONFIG_HOME, dir.join("config"))
        .env(synth::env::XDG_DATA_HOME, dir.join("data"))
        .env(synth::env::XDG_STATE_HOME, dir.join("state"))
        .env_remove(synth::env::SYNTH_HOME)
        .output()
        .expect("run synth");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
}

/// `exe update {args} --json`, as what it did.
fn update(exe: &Path, dir: &Path, args: &[&str]) -> Updated {
    let out = synth(exe, dir, &[&["update", "--json"], args].concat());
    serde_json::from_slice(&out).expect("update --json")
}

/// A copy of the test binary in `dir/bin`, as an install would place it.
fn installed(dir: &Path) -> PathBuf {
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).expect("create bin");
    let exe = bin.join(format!("synth{}", std::env::consts::EXE_SUFFIX));
    std::fs::copy(env!("CARGO_BIN_EXE_synth"), &exe).expect("copy synth");
    exe.canonicalize().expect("canonical path")
}

/// The live release list, a download, the sha256 digest, and the unpack,
/// replacing nothing.
#[test]
#[ignore = "network: GitHub releases"]
fn update_dry_run() {
    let dir = tempfile::tempdir().expect("scratch folder");
    let exe = installed(dir.path());
    let updated = update(&exe, dir.path(), &["--dry-run"]);
    assert_eq!(updated.sync, None, "nothing installed, nothing synced");
    let outcome = updated.outcome;
    let Outcome::Checked { to, .. } = &outcome else {
        panic!("{outcome:?}");
    };
    assert_eq!(
        outcome,
        Outcome::Checked {
            to: to.clone(),
            path: exe
        }
    );
}

/// The copy is replaced while it runs, and the new binary's sync of the
/// home folder runs: it syncs, or a build from before `edit` fails to. A
/// dev build's version carries `+sha`, so it is never this build's.
#[test]
#[ignore = "network: GitHub releases"]
fn update_replaces_itself() {
    let dir = tempfile::tempdir().expect("scratch folder");
    let exe = installed(dir.path());
    synth(&exe, dir.path(), &["edit", "--sync"]);
    let updated = update(&exe, dir.path(), &["--dev"]);
    assert!(
        matches!(updated.sync, Some(Sync::Synced | Sync::Failed { .. })),
        "{updated:?}"
    );
    let outcome = updated.outcome;
    let Outcome::Installed { to, .. } = &outcome else {
        panic!("{outcome:?}");
    };
    assert_ne!(to, synth::release::VERSION);
    assert_eq!(
        outcome,
        Outcome::Installed {
            from: synth::release::VERSION.to_string(),
            to: to.clone(),
            path: exe,
        }
    );
}
