//! `update` against the live GitHub releases and a real self-replace.
//! `cargo test` skips them; `mise run test:update` runs them, and
//! `mise run tests` runs everything.

use std::path::{Path, PathBuf};
use std::process::Command;

use dawesome::update::{Channel, Error, Outcome, Sync, Updated};

/// `exe {args}` in `dir`'s XDG folders; its stdout, once it succeeds.
fn dawesome(exe: &Path, dir: &Path, args: &[&str]) -> Vec<u8> {
    let out = Command::new(exe)
        .args(args)
        .env(dawesome::env::XDG_CONFIG_HOME, dir.join("config"))
        .env(dawesome::env::XDG_DATA_HOME, dir.join("data"))
        .env(dawesome::env::XDG_STATE_HOME, dir.join("state"))
        .env_remove(dawesome::env::DAWESOME_HOME)
        .output()
        .expect("run dawesome");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
}

/// `exe update {args} --json`, as what it did.
fn update(exe: &Path, dir: &Path, args: &[&str]) -> Updated {
    let out = dawesome(exe, dir, &[&["update", "--json"], args].concat());
    serde_json::from_slice(&out).expect("update --json")
}

/// Whether no release on `channel` carries this platform's archive yet,
/// as before a new platform's first release.
#[allow(clippy::print_stderr)]
fn unreleased(channel: &Channel) -> bool {
    let none = matches!(
        dawesome::update::run(channel, true),
        Err(Error::NoRelease { .. })
    );
    if none {
        eprintln!("update test skipped, no {channel:?} release has this platform's archive");
    }
    none
}

/// A copy of the test binary in `dir/bin`, as an install would place it.
fn installed(dir: &Path) -> PathBuf {
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).expect("create bin");
    let exe = bin.join(format!("dawesome{}", std::env::consts::EXE_SUFFIX));
    std::fs::copy(env!("CARGO_BIN_EXE_dawesome"), &exe).expect("copy dawesome");
    exe.canonicalize().expect("canonical path")
}

/// The live release list, a download, the sha256 digest, and the unpack,
/// replacing nothing.
#[test]
#[ignore = "network: GitHub releases"]
fn update_dry_run() {
    if unreleased(&Channel::Stable) {
        return;
    }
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
            from: dawesome::release::VERSION.to_string(),
            to: to.clone(),
            path: exe
        }
    );
}

/// The copy is replaced while it runs, and the new binary's sync of the
/// home folder runs: it syncs, or a build from before `edit` fails to.
/// Right after a release the highest build is this one, so the test skips.
#[test]
#[ignore = "network: GitHub releases"]
#[allow(clippy::print_stderr)]
fn update_replaces_itself() {
    if unreleased(&Channel::Dev(None)) {
        return;
    }
    let dir = tempfile::tempdir().expect("scratch folder");
    let exe = installed(dir.path());
    dawesome(&exe, dir.path(), &["edit", "--sync"]);
    let updated = update(&exe, dir.path(), &["--dev"]);
    if matches!(&updated.outcome, Outcome::Current { version } if version == dawesome::release::VERSION)
    {
        eprintln!(
            "update round trip skipped, the highest build is this one, {}",
            dawesome::release::VERSION
        );
        return;
    }
    assert!(
        matches!(updated.sync, Some(Sync::Synced | Sync::Failed { .. })),
        "{updated:?}"
    );
    let outcome = updated.outcome;
    let Outcome::Installed { to, .. } = &outcome else {
        panic!("{outcome:?}");
    };
    assert_ne!(to, dawesome::release::VERSION);
    assert_eq!(
        outcome,
        Outcome::Installed {
            from: dawesome::release::VERSION.to_string(),
            to: to.clone(),
            path: exe,
        }
    );
}
