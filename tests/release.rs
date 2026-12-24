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

fn tagged(tags: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("scratch folder");
    git(dir.path(), &["init", "--quiet", "--initial-branch", "main"]);
    for tag in tags {
        commit(dir.path(), tag);
        git(dir.path(), &["tag", tag]);
    }
    dir
}

/// A run of `release:next` in `dir`: a `gh` that answers each merge's
/// labels from `labels`, by commit, and a `mise` that sets nothing, stand in
/// for the network and the crate.
fn next(dir: &Path, env: &[(&str, &str)], labels: &[(&str, &str)]) -> Option<Vec<String>> {
    next_with(dir, env, labels, "#!/usr/bin/env bash\n")
}

/// [`next`] with `mise` as the stand-in for the crate's version setter.
fn next_with(
    dir: &Path,
    env: &[(&str, &str)],
    labels: &[(&str, &str)],
    mise: &str,
) -> Option<Vec<String>> {
    let bin = tempfile::tempdir().expect("scratch folder");
    // `gh api repos/<repo>/commits/<sha>/pulls --jq ...`
    let mut gh = String::from("#!/usr/bin/env bash\ncase ${2#*/commits/} in\n");
    for (sha, label) in labels {
        gh.push_str(&format!("{sha}/pulls) echo {label} ;;\n"));
    }
    gh.push_str("esac\n");
    for (name, body) in [("gh", gh.as_str()), ("mise", mise)] {
        let path = bin.path().join(name);
        std::fs::write(&path, body).expect("write a stand-in");
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
            .expect("make it runnable");
    }
    let search = format!(
        "{}:{}",
        bin.path().display(),
        std::env::var("PATH").unwrap()
    );
    let task = concat!(env!("CARGO_MANIFEST_DIR"), "/mise-tasks/release/next");
    let out = Command::new("bash")
        .arg(task)
        .current_dir(dir)
        .env("PATH", search)
        .env("GITHUB_REPOSITORY", "o/r")
        .env_remove("GITHUB_OUTPUT")
        .env_remove("GITHUB_REF")
        .env_remove("GITHUB_REF_NAME")
        .env_remove("GITHUB_EVENT_NAME")
        .env_remove("PART")
        .env_remove("usage_dry_run")
        .envs(env.iter().copied())
        .output()
        .expect("run release:next");
    out.status.success().then(|| {
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|line| line.contains('='))
            .map(str::to_string)
            .collect()
    })
}

fn sha(dir: &Path, rev: &str) -> String {
    let out = Command::new("git")
        .args(["rev-parse", rev])
        .current_dir(dir)
        .output()
        .expect("run git");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

const MAIN: (&str, &str) = ("GITHUB_REF", "refs/heads/main");
const DISPATCH: (&str, &str) = ("GITHUB_EVENT_NAME", "workflow_dispatch");
const PUSH: (&str, &str) = ("GITHUB_EVENT_NAME", "push");
const DRY: (&str, &str) = ("usage_dry_run", "true");

fn release(dir: &Path, part: &str) -> Option<Vec<String>> {
    next(dir, &[MAIN, DISPATCH, ("PART", part), DRY], &[])
}

/// The `version=` line.
fn version(out: &[String]) -> &str {
    out.iter()
        .find_map(|line| line.strip_prefix("version="))
        .expect("a version")
}

#[test]
fn a_manual_run_on_main_releases_its_part_of_the_latest_release() {
    let dir = tagged(&["v0.40.2", "v0.40.3"]);
    let dir = dir.path();
    commit(dir, "work");
    let head = sha(dir, "HEAD");
    assert_eq!(
        release(dir, "minor").unwrap(),
        [
            "release=true",
            "version=0.41.0",
            &format!("sha={head}"),
            "prerelease=false"
        ]
    );
    assert_eq!(version(&release(dir, "patch").unwrap()), "0.40.4");
    assert_eq!(version(&release(dir, "major").unwrap()), "1.0.0");
    assert_eq!(release(dir, "beta"), None);
}

/// Old alphas and betas sort above the latest release, so counting them
/// would skip one.
#[test]
fn only_release_tags_count() {
    let dir = tagged(&[
        "v0.40.3",
        "v0.40.4-alpha.9+abc1234.turk-one-scope",
        "v0.41.0-beta.1",
        "v0.40.3+def5678",
    ]);
    assert_eq!(version(&release(dir.path(), "patch").unwrap()), "0.40.4");
}

#[test]
fn nothing_counts_without_a_release_tag() {
    let dir = tagged(&["v0.1.0-dev.1+aaaaaaa"]);
    assert_eq!(release(dir.path(), "patch"), None);
}

#[test]
fn a_push_releases_the_highest_label_since_the_latest_release() {
    let dir = tagged(&["v0.40.3"]);
    let dir = dir.path();
    commit(dir, "patched");
    let patched = sha(dir, "HEAD");
    commit(dir, "minor");
    let minor = sha(dir, "HEAD");
    commit(dir, "unlabelled");
    // a label without the `v.` is not a release label
    let unlabelled = sha(dir, "HEAD");
    let labels = [
        (patched.as_str(), "v.patch"),
        (minor.as_str(), "v.minor"),
        (unlabelled.as_str(), "major"),
    ];
    let out = next(dir, &[MAIN, PUSH, DRY], &labels).unwrap();
    assert_eq!(out[..2], ["release=true", "version=0.41.0"]);
}

#[test]
fn a_push_with_no_labelled_merge_is_a_dev_build() {
    let dir = tagged(&["v0.40.3"]);
    let dir = dir.path();
    commit(dir, "unlabelled");
    let unlabelled = sha(dir, "HEAD");
    commit(dir, "no pr");
    let short = &sha(dir, "HEAD")[..7];
    let out = next(dir, &[MAIN, PUSH, DRY], &[(&unlabelled, "other")]).unwrap();
    assert_eq!(out[0], "release=false");
    assert_eq!(version(&out), format!("0.40.4-dev.2+{short}"));
    assert_eq!(out[3], "prerelease=true");
}

#[test]
fn a_branch_builds_a_dev_build_whatever_its_part() {
    let dir = tagged(&["v0.40.3"]);
    let dir = dir.path();
    commit(dir, "one");
    commit(dir, "two");
    let short = &sha(dir, "HEAD")[..7];
    let branch = [
        ("GITHUB_REF", "refs/heads/turk/x"),
        ("GITHUB_REF_NAME", "turk/x"),
        DISPATCH,
        ("PART", "major"),
        DRY,
    ];
    let out = next(dir, &branch, &[]).unwrap();
    assert_eq!(out[0], "release=false");
    assert_eq!(version(&out), format!("0.40.4-dev.2+{short}.turk-x"));
}

const OPTIONS: &str = "lua/config/options.lua";

/// A repository released at v0.40.3 whose options.lua names `0.40.0`, then
/// changed or not since.
fn with_options(changed: bool) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("scratch folder");
    let path = dir.path();
    git(path, &["init", "--quiet", "--initial-branch", "main"]);
    std::fs::create_dir_all(path.join("lua/config")).unwrap();
    let options = |rest: &str| {
        format!(
            "return {{\n\t{{ \"version\", \"0.40.0\", \"string\", \"the release\" }},{rest}\n}}\n"
        )
    };
    std::fs::write(path.join(OPTIONS), options("")).unwrap();
    git(path, &["add", OPTIONS]);
    commit(path, "options");
    git(path, &["tag", "v0.40.3"]);
    if changed {
        std::fs::write(path.join(OPTIONS), options("\n\t{ \"new\", 1 },")).unwrap();
        git(path, &["add", OPTIONS]);
    }
    commit(path, "since");
    dir
}

fn named(dir: &Path) -> String {
    let options = std::fs::read_to_string(dir.join(OPTIONS)).unwrap();
    options.lines().nth(1).unwrap().to_string()
}

#[test]
fn a_release_stamps_options_only_when_they_changed() {
    let dir = with_options(true);
    let dir = dir.path();
    next(dir, &[MAIN, DISPATCH, ("PART", "patch")], &[]).unwrap();
    assert!(named(dir).contains("\"0.40.4\""), "{}", named(dir));

    let dir = with_options(false);
    let dir = dir.path();
    next(dir, &[MAIN, DISPATCH, ("PART", "patch")], &[]).unwrap();
    assert!(named(dir).contains("\"0.40.0\""), "{}", named(dir));
}

#[test]
fn a_dev_build_never_stamps_options() {
    let dir = with_options(true);
    let dir = dir.path();
    next(dir, &[MAIN, PUSH], &[]).unwrap();
    assert!(named(dir).contains("\"0.40.0\""), "{}", named(dir));
}

#[test]
fn a_dry_run_stamps_nothing() {
    let dir = with_options(true);
    let dir = dir.path();
    next(dir, &[MAIN, DISPATCH, ("PART", "patch"), DRY], &[]).unwrap();
    assert!(named(dir).contains("\"0.40.0\""), "{}", named(dir));
}

/// `origin`, a bare repository whose main holds the version files, Cargo.toml
/// at 0.41.0, and
/// `work`, a clone of it, as release.yml checks out main.
fn published() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("scratch folder");
    let path = dir.path();
    git(
        path,
        &[
            "init",
            "--quiet",
            "--bare",
            "--initial-branch",
            "main",
            "origin",
        ],
    );
    git(path, &["clone", "--quiet", "origin", "work"]);
    let work = path.join("work");
    set_version(&work, "0.41.0");
    std::fs::write(work.join("Cargo.lock"), "").unwrap();
    std::fs::create_dir_all(work.join("lua/config")).unwrap();
    std::fs::write(work.join(OPTIONS), "").unwrap();
    git(&work, &["add", "Cargo.toml", "Cargo.lock", OPTIONS]);
    commit(&work, "work");
    git(
        &work,
        &["push", "--quiet", "origin", "HEAD:refs/heads/main"],
    );
    dir
}

/// Cargo.toml at `version` in the tree, as release:next sets it.
fn set_version(dir: &Path, version: &str) {
    std::fs::write(dir.join("Cargo.toml"), format!("version = \"{version}\"\n"))
        .expect("write Cargo.toml");
}

/// A run of `release:tag` in `dir` for `version`, built from `built`;
/// whether it succeeded.
fn tag(dir: &Path, version: &str, built: &str) -> bool {
    let task = concat!(env!("CARGO_MANIFEST_DIR"), "/mise-tasks/release/tag");
    Command::new("bash")
        .arg(task)
        .current_dir(dir)
        .env("VERSION", version)
        .env("SHA", built)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "test")
        .env("GIT_AUTHOR_EMAIL", "test@example.invalid")
        .env("GIT_COMMITTER_NAME", "test")
        .env("GIT_COMMITTER_EMAIL", "test@example.invalid")
        .output()
        .expect("run release:tag")
        .status
        .success()
}

#[test]
fn a_release_commits_its_version_on_the_build_and_tags_that() {
    let dir = published();
    let (origin, work) = (dir.path().join("origin"), dir.path().join("work"));
    let built = sha(&work, "HEAD");
    set_version(&work, "0.42.0");
    assert!(tag(&work, "0.42.0", &built));
    assert_eq!(sha(&origin, "v0.42.0"), sha(&origin, "main"));
    assert_eq!(sha(&origin, "main^"), built);
}

/// As when a run committed the version and failed before tagging.
#[test]
fn a_tree_already_at_the_version_tags_the_build_itself() {
    let dir = published();
    let (origin, work) = (dir.path().join("origin"), dir.path().join("work"));
    let built = sha(&work, "HEAD");
    assert!(tag(&work, "0.41.0", &built));
    assert_eq!(sha(&origin, "v0.41.0"), built);
    assert_eq!(sha(&origin, "main"), built);
}

/// A re-run after the push, in a fresh checkout of the released main.
#[test]
fn a_tag_already_naming_this_build_is_left_as_is() {
    let dir = published();
    let (origin, work) = (dir.path().join("origin"), dir.path().join("work"));
    let built = sha(&work, "HEAD");
    set_version(&work, "0.42.0");
    assert!(tag(&work, "0.42.0", &built));
    let released = sha(&origin, "main");

    git(dir.path(), &["clone", "--quiet", "origin", "rerun"]);
    let rerun = dir.path().join("rerun");
    set_version(&rerun, "0.42.0");
    assert!(tag(&rerun, "0.42.0", &built));
    assert_eq!(sha(&origin, "main"), released);
    assert_eq!(sha(&origin, "v0.42.0"), released);
}

#[test]
fn a_tag_naming_another_commit_is_no_release() {
    let dir = published();
    let work = dir.path().join("work");
    let built = sha(&work, "HEAD");
    commit(&work, "other");
    git(&work, &["tag", "v0.42.0"]);
    git(&work, &["reset", "--quiet", "--hard", &built]);
    set_version(&work, "0.42.0");
    assert!(!tag(&work, "0.42.0", &built));
}

#[test]
fn main_moved_by_code_is_no_release() {
    let dir = published();
    let (origin, work) = (dir.path().join("origin"), dir.path().join("work"));
    let built = sha(&work, "HEAD");
    std::fs::write(work.join("main.rs"), "fn main() {}\n").unwrap();
    git(&work, &["add", "main.rs"]);
    commit(&work, "moved");
    set_version(&work, "0.42.0");
    assert!(!tag(&work, "0.42.0", &built));
    assert_eq!(sha(&origin, "main"), built);
}

/// bench.yml commits its results to main while the release builds.
#[test]
fn main_moved_by_bench_results_is_still_the_build() {
    let dir = published();
    let (origin, work) = (dir.path().join("origin"), dir.path().join("work"));
    let built = sha(&work, "HEAD");
    std::fs::create_dir_all(work.join("benches/results")).unwrap();
    std::fs::write(work.join("benches/results/1.toml"), "").unwrap();
    git(&work, &["add", "benches"]);
    commit(&work, "bench");
    let benched = sha(&work, "HEAD");
    set_version(&work, "0.42.0");
    assert!(tag(&work, "0.42.0", &built));
    assert_eq!(sha(&origin, "v0.42.0"), sha(&origin, "main"));
    assert_eq!(sha(&origin, "main^"), benched);
}

/// Cargo.toml may be ahead of the latest tag, as when a release committed
/// its version and never tagged it, and cargo set-version refuses to go
/// back; a dev build never asks it.
#[test]
fn a_dev_build_never_sets_the_version() {
    let dir = with_options(true);
    let refuses = "#!/usr/bin/env bash\nexit 1\n";
    assert!(next_with(dir.path(), &[MAIN, PUSH], &[], refuses).is_some());
    assert!(next_with(
        dir.path(),
        &[MAIN, DISPATCH, ("PART", "patch")],
        &[],
        refuses
    )
    .is_none());
}
