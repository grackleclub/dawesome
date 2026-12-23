//! Unix only: Windows runners have no plain bash.
#![cfg(unix)]

use std::path::Path;
use std::process::Command;

/// Isolated from the user's git config.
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

fn commit(dir: &Path, message: &str) {
    git(
        dir,
        &["commit", "--quiet", "--allow-empty", "--message", message],
    );
}

/// A repository with one commit per tag, each tagged.
fn tagged(tags: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("scratch folder");
    git(dir.path(), &["init", "--quiet", "--initial-branch", "main"]);
    for tag in tags {
        commit(dir.path(), tag);
        git(dir.path(), &["tag", tag]);
    }
    dir
}

/// Runs `task` in `dir` with `env`; its `key=value` lines, or `None` when
/// it fails.
fn task(dir: &Path, task: &str, env: &[(&str, &str)]) -> Option<Vec<String>> {
    let path = format!("{}/mise-tasks/{task}", env!("CARGO_MANIFEST_DIR"));
    let out = Command::new("bash")
        .arg(path)
        .current_dir(dir)
        .env_remove("GITHUB_OUTPUT")
        .envs(env.iter().copied())
        .output()
        .expect("run the task");
    out.status.success().then(|| {
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|line| line.contains('='))
            .map(str::to_string)
            .collect()
    })
}

fn bump(dir: &Path, part: &str) -> Option<Vec<String>> {
    task(
        dir,
        "release/bump",
        &[("usage_part", part), ("usage_dry_run", "true")],
    )
}

fn sha(dir: &Path, rev: &str) -> String {
    let out = Command::new("git")
        .args(["rev-parse", rev])
        .current_dir(dir)
        .output()
        .expect("run git");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Alphas sort above the latest release, so counting them would skip one.
#[test]
fn bump_counts_from_the_latest_release_tag_not_alphas() {
    let dir = tagged(&[
        "v0.40.3",
        "v0.40.4-alpha.9+abc1234.turk-one-scope",
        "v0.41.0-alpha.1+aaaaaaa",
        "v0.40.3+def5678",
    ]);
    let dir = dir.path();
    assert_eq!(bump(dir, "patch").unwrap(), ["version=0.40.4"]);
    assert_eq!(bump(dir, "minor").unwrap(), ["version=0.41.0"]);
    assert_eq!(bump(dir, "major").unwrap(), ["version=1.0.0"]);
    assert_eq!(bump(dir, "beta").unwrap(), ["version=0.40.4-beta.1"]);
}

#[test]
fn a_beta_moves_to_its_next_and_a_patch_past_its_release() {
    let dir = tagged(&["v0.40.3", "v0.41.0-beta.1"]);
    let dir = dir.path();
    assert_eq!(bump(dir, "beta").unwrap(), ["version=0.41.0-beta.2"]);
    assert_eq!(bump(dir, "minor").unwrap(), ["version=0.41.0"]);
    assert_eq!(bump(dir, "patch").unwrap(), ["version=0.40.4"]);
}

#[test]
fn bump_needs_a_release_tag() {
    let dir = tagged(&["v0.1.0-alpha.1+aaaaaaa"]);
    assert_eq!(bump(dir.path(), "patch"), None);
}

fn dispatch(dir: &Path, part: &str, at: &str) -> Option<Vec<String>> {
    task(
        dir,
        "release/part",
        &[
            ("GITHUB_REF", "refs/heads/main"),
            ("GITHUB_EVENT_NAME", "workflow_dispatch"),
            ("PART", part),
            ("REF", at),
        ],
    )
}

#[test]
fn a_dispatch_releases_a_main_commit_past_the_latest_tag_only() {
    let dir = tagged(&["v0.40.2", "v0.40.3"]);
    let dir = dir.path();
    commit(dir, "older");
    let older = sha(dir, "HEAD");
    commit(dir, "tip");
    git(dir, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(dir, &["checkout", "--quiet", "-b", "side", "v0.40.3"]);
    commit(dir, "side");
    let side = sha(dir, "HEAD");

    let tip = sha(dir, "origin/main");
    assert_eq!(
        dispatch(dir, "minor", "").unwrap(),
        ["release=true", "part=minor", &format!("sha={tip}")]
    );
    assert_eq!(
        dispatch(dir, "patch", &older).unwrap(),
        ["release=true", "part=patch", &format!("sha={older}")]
    );
    // before the latest tag, off main, or not a part a dispatch takes
    assert_eq!(dispatch(dir, "patch", "v0.40.2"), None);
    assert_eq!(dispatch(dir, "patch", &side), None);
    assert_eq!(dispatch(dir, "beta", ""), None);
}

#[test]
fn a_branch_never_releases() {
    let dir = tagged(&["v0.40.3"]);
    let out = task(
        dir.path(),
        "release/part",
        &[
            ("GITHUB_REF", "refs/heads/turk/x"),
            ("GITHUB_EVENT_NAME", "workflow_dispatch"),
            ("GITHUB_SHA", "abc1234"),
            ("PART", "major"),
        ],
    );
    assert_eq!(out.unwrap(), ["release=false", "part=", "sha=abc1234"]);
}

fn name(dir: &Path, release: &str, version: &str, at: &str) -> Vec<String> {
    let output = dir.join(".output");
    let sha = sha(dir, "HEAD");
    task(
        dir,
        "release/name",
        &[
            ("RELEASE", release),
            ("VERSION", version),
            ("GITHUB_REF", &format!("refs/heads/{at}")),
            ("GITHUB_REF_NAME", at),
            ("GITHUB_SHA", &sha),
            ("GITHUB_OUTPUT", output.to_str().unwrap()),
        ],
    )
    .unwrap()
}

#[test]
fn a_branch_build_is_an_alpha_counted_from_the_latest_tag() {
    let dir = tagged(&["v0.40.3"]);
    let dir = dir.path();
    commit(dir, "one");
    commit(dir, "two");
    let short = sha(dir, "HEAD")[..7].to_string();
    assert_eq!(
        name(dir, "false", "", "turk/x")[0],
        format!("tag=v0.40.4-alpha.2+{short}.turk-x")
    );
    assert_eq!(name(dir, "true", "0.41.0", "main")[0], "tag=v0.41.0");
}

#[test]
fn a_build_after_a_beta_names_the_beta() {
    let dir = tagged(&["v0.40.3", "v0.41.0-beta.1"]);
    let dir = dir.path();
    commit(dir, "one");
    let short = sha(dir, "HEAD")[..7].to_string();
    assert_eq!(
        name(dir, "false", "", "main")[0],
        format!("tag=v0.41.0-beta.1.1+{short}")
    );
}
