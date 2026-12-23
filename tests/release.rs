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

fn bump(dir: &Path, part: &str, beta: bool) -> Option<Vec<String>> {
    let beta = if beta { "true" } else { "false" };
    task(
        dir,
        "release/bump",
        &[
            ("usage_part", part),
            ("usage_beta", beta),
            ("usage_dry_run", "true"),
        ],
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
    assert_eq!(bump(dir, "patch", false).unwrap(), ["version=0.40.4"]);
    assert_eq!(bump(dir, "minor", false).unwrap(), ["version=0.41.0"]);
    assert_eq!(bump(dir, "major", false).unwrap(), ["version=1.0.0"]);
}

#[test]
fn betas_count_up_until_the_release_promotes_them() {
    let dir = tagged(&["v0.40.3"]);
    let dir = dir.path();
    assert_eq!(bump(dir, "minor", true).unwrap(), ["version=0.41.0-beta.1"]);
    git(dir, &["tag", "v0.41.0-beta.1"]);
    assert_eq!(bump(dir, "minor", true).unwrap(), ["version=0.41.0-beta.2"]);
    git(dir, &["tag", "v0.41.0-beta.2"]);
    assert_eq!(bump(dir, "minor", false).unwrap(), ["version=0.41.0"]);
}

#[test]
fn a_release_passes_over_betas_of_a_lower_part() {
    let dir = tagged(&["v0.40.3", "v0.40.4-beta.2"]);
    let dir = dir.path();
    assert_eq!(bump(dir, "minor", false).unwrap(), ["version=0.41.0"]);
    assert_eq!(bump(dir, "minor", true).unwrap(), ["version=0.41.0-beta.1"]);
    assert_eq!(bump(dir, "patch", false).unwrap(), ["version=0.40.4"]);
}

#[test]
fn bump_needs_a_release_tag() {
    let dir = tagged(&["v0.1.0-alpha.1+aaaaaaa"]);
    assert_eq!(bump(dir.path(), "patch", false), None);
}

fn dispatch(dir: &Path, part: &str, at: &str, beta: &str) -> Option<Vec<String>> {
    task(
        dir,
        "release/part",
        &[
            ("GITHUB_REF", "refs/heads/main"),
            ("GITHUB_EVENT_NAME", "workflow_dispatch"),
            ("PART", part),
            ("REF", at),
            ("BETA", beta),
        ],
    )
}

/// A main with an older commit and its tip past v0.40.3, and a side branch
/// off v0.40.3; the shas of the older commit, the tip and the side.
fn main_and_side(dir: &Path) -> (String, String, String) {
    commit(dir, "older");
    let older = sha(dir, "HEAD");
    commit(dir, "tip");
    git(dir, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(dir, &["checkout", "--quiet", "-b", "side", "v0.40.3"]);
    commit(dir, "side");
    (older, sha(dir, "origin/main"), sha(dir, "HEAD"))
}

#[test]
fn a_dispatch_releases_a_main_commit_past_the_latest_tag_only() {
    let dir = tagged(&["v0.40.2", "v0.40.3"]);
    let dir = dir.path();
    let (older, tip, side) = main_and_side(dir);
    assert_eq!(
        dispatch(dir, "minor", "", "false").unwrap(),
        [
            "release=true",
            "part=minor",
            "beta=false",
            &format!("sha={tip}")
        ]
    );
    assert_eq!(
        dispatch(dir, "patch", &older, "true").unwrap(),
        [
            "release=true",
            "part=patch",
            "beta=true",
            &format!("sha={older}")
        ]
    );
    assert_eq!(dispatch(dir, "patch", "v0.40.2", "false"), None);
    assert_eq!(dispatch(dir, "patch", &side, "false"), None);
    assert_eq!(dispatch(dir, "beta", "", "false"), None);
}

#[test]
fn a_beta_off_main_is_refused() {
    let dir = tagged(&["v0.40.2", "v0.40.3"]);
    let dir = dir.path();
    let (_, _, side) = main_and_side(dir);
    assert_eq!(dispatch(dir, "minor", &side, "true"), None);
    assert_eq!(dispatch(dir, "minor", "v0.40.2", "true"), None);
}

#[test]
fn a_branch_never_releases_beta_or_not() {
    let dir = tagged(&["v0.40.3"]);
    let out = task(
        dir.path(),
        "release/part",
        &[
            ("GITHUB_REF", "refs/heads/turk/x"),
            ("GITHUB_EVENT_NAME", "workflow_dispatch"),
            ("GITHUB_SHA", "abc1234"),
            ("PART", "major"),
            ("BETA", "true"),
        ],
    );
    assert_eq!(
        out.unwrap(),
        ["release=false", "part=", "beta=false", "sha=abc1234"]
    );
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

/// Runs `release:part` for a push of HEAD, with a `gh` that answers each
/// merge's labels from `labels`, by commit.
fn pushed(dir: &Path, labels: &[(&str, &str)]) -> Vec<String> {
    let bin = dir.join(".bin");
    std::fs::create_dir(&bin).expect("make .bin");
    // `gh api repos/<repo>/commits/<sha>/pulls --jq ...`
    let mut gh = String::from("#!/usr/bin/env bash\ncase ${2#*/commits/} in\n");
    for (sha, label) in labels {
        gh.push_str(&format!("{sha}/pulls) echo {label} ;;\n"));
    }
    gh.push_str("esac\n");
    let path = bin.join("gh");
    std::fs::write(&path, gh).expect("write gh");
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod gh");
    let search = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let head = sha(dir, "HEAD");
    task(
        dir,
        "release/part",
        &[
            ("PATH", &search),
            ("GITHUB_REF", "refs/heads/main"),
            ("GITHUB_EVENT_NAME", "push"),
            ("GITHUB_SHA", &head),
            ("GITHUB_REPOSITORY", "o/r"),
        ],
    )
    .unwrap()
}

#[test]
fn a_push_releases_the_highest_label_since_the_latest_tag() {
    let dir = tagged(&["v0.40.3"]);
    let dir = dir.path();
    commit(dir, "patched");
    let patched = sha(dir, "HEAD");
    commit(dir, "minor");
    let minor = sha(dir, "HEAD");
    commit(dir, "unlabelled");
    let out = pushed(dir, &[(&patched, "patch"), (&minor, "minor")]);
    assert_eq!(out[..2], ["release=true", "part=minor"]);
}

#[test]
fn a_push_with_no_labelled_merge_is_an_alpha() {
    let dir = tagged(&["v0.40.3"]);
    let dir = dir.path();
    commit(dir, "unlabelled");
    let unlabelled = sha(dir, "HEAD");
    commit(dir, "no pr");
    let out = pushed(dir, &[(&unlabelled, "other")]);
    assert_eq!(out[..2], ["release=false", "part="]);
}
