//! `mise-tasks/version` against a scratch repository's tags.
//! Unix only: the task runs on Linux runners, and Windows has no plain bash.
#![cfg(unix)]

use std::path::Path;
use std::process::Command;

/// `git {args}` in `dir`, isolated from the user's git config.
fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "test")
        .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
        .env("GIT_COMMITTER_NAME", "test")
        .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
        .output()
        .expect("run git");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A commit whose Cargo.toml holds `version`.
fn commit(dir: &Path, version: &str) {
    let toml = format!("[package]\nname = \"x\"\nversion = \"{version}\"\n");
    std::fs::write(dir.join("Cargo.toml"), toml).expect("write Cargo.toml");
    git(dir, &["add", "Cargo.toml"]);
    git(dir, &["commit", "--quiet", "--message", version]);
}

/// The task's `key=value` lines.
fn version(dir: &Path, base: &str) -> Vec<String> {
    let task = concat!(env!("CARGO_MANIFEST_DIR"), "/mise-tasks/version");
    let out = Command::new("bash")
        .arg(task)
        .current_dir(dir)
        .env("VERSION_BASE", base)
        .env_remove("VERSION_FLOOR")
        .env_remove("GITHUB_OUTPUT")
        .output()
        .expect("run mise-tasks/version");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|line| line.contains('='))
        .map(str::to_string)
        .collect()
}

/// Alphas of every shape, some above the bump, are not versions:
/// the bump compares with the latest stable and releases.
#[test]
fn alpha_tags_are_ignored() {
    let dir = tempfile::tempdir().expect("scratch folder");
    let dir = dir.path();
    git(dir, &["init", "--quiet"]);
    commit(dir, "0.40.3");
    for tag in [
        "v0.40.3",
        "v0.40.3+def5678",
        "v0.40.4-alpha.2+abc1234",
        "v0.40.4-alpha.9+abc1234.turk-one-scope",
        "v0.41.0-beta.1.2+bbbbbbb",
        "v0.41.0-alpha.1+aaaaaaa",
    ] {
        git(dir, &["tag", tag]);
    }
    commit(dir, "0.40.4");
    assert_eq!(version(dir, "latest"), ["version=0.40.4", "release=true"]);
}
