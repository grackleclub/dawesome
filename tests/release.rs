//! `release:next` and `lint:version` in scratch repositories.
//! Unix only: Windows runners have no plain bash.
#![cfg(unix)]

use std::path::Path;
use std::process::{Command, Output};

const OPTIONS: &str = "lua/config/options.lua";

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

fn sha(dir: &Path) -> String {
    let out = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(dir)
        .output()
        .expect("run git");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Cargo.toml at `version` and options.lua naming `stamp`, committed.
fn commit(dir: &Path, version: &str, stamp: &str) {
    std::fs::create_dir_all(dir.join("lua/config")).expect("create lua/config");
    std::fs::write(
        dir.join("Cargo.toml"),
        format!("[package]\nname = \"x\"\nversion = \"{version}\"\n"),
    )
    .expect("write Cargo.toml");
    std::fs::write(
        dir.join(OPTIONS),
        format!("return {{\n\t{{ \"version\", \"{stamp}\", \"string\", \"\" }},\n}}\n"),
    )
    .expect("write options.lua");
    git(dir, &["add", "Cargo.toml", OPTIONS]);
    git(
        dir,
        &["commit", "--quiet", "--allow-empty", "--message", version],
    );
}

/// main at 0.40.3, released and tagged.
fn released() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("scratch folder");
    git(dir.path(), &["init", "--quiet", "--initial-branch", "main"]);
    commit(dir.path(), "0.40.3", "0.40.3");
    git(dir.path(), &["tag", "v0.40.3"]);
    dir
}

fn task(dir: &Path, name: &str, env: &[(&str, &str)]) -> Output {
    let path = format!("{}/mise-tasks/{name}", env!("CARGO_MANIFEST_DIR"));
    Command::new("bash")
        .arg(path)
        .current_dir(dir)
        .env_remove("GITHUB_OUTPUT")
        .env_remove("GITHUB_REF")
        .env_remove("GITHUB_REF_NAME")
        .env_remove("VERSION_BASE")
        .envs(env.iter().copied())
        .output()
        .expect("run the task")
}

/// `release:next`'s `key=value` lines, once it succeeds.
fn next(dir: &Path, env: &[(&str, &str)]) -> Option<Vec<String>> {
    let out = task(dir, "release/next", env);
    out.status.success().then(|| {
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::to_string)
            .collect()
    })
}

const MAIN: (&str, &str) = ("GITHUB_REF", "refs/heads/main");

#[test]
fn main_releases_a_version_with_no_tag() {
    let dir = released();
    commit(dir.path(), "0.41.0", "0.40.3");
    let head = sha(dir.path());
    assert_eq!(
        next(dir.path(), &[MAIN]).unwrap(),
        [
            "release=true",
            "version=0.41.0",
            &format!("sha={head}"),
            "prerelease=false"
        ]
    );
}

/// The next push after a release, or a re-run once it is tagged.
#[test]
fn main_with_a_tagged_version_is_a_dev_build_of_the_next() {
    let dir = released();
    commit(dir.path(), "0.40.3", "0.40.3");
    let short = &sha(dir.path())[..7];
    let out = next(dir.path(), &[MAIN]).unwrap();
    assert_eq!(out[0], "release=false");
    assert_eq!(out[1], format!("version=0.40.4-dev.2+{short}"));
    assert_eq!(out[3], "prerelease=true");
}

#[test]
fn a_branch_is_a_dev_build_even_with_a_bump() {
    let dir = released();
    commit(dir.path(), "0.41.0", "0.40.3");
    let short = &sha(dir.path())[..7];
    let branch = [
        ("GITHUB_REF", "refs/heads/turk/x"),
        ("GITHUB_REF_NAME", "turk/x"),
    ];
    let out = next(dir.path(), &branch).unwrap();
    assert_eq!(out[0], "release=false");
    assert_eq!(out[1], format!("version=0.41.0-dev.2+{short}.turk-x"));
}

#[test]
fn a_branch_at_a_released_version_is_a_dev_build_of_the_next() {
    let dir = released();
    commit(dir.path(), "0.40.3", "0.40.3");
    let short = &sha(dir.path())[..7];
    let branch = [
        ("GITHUB_REF", "refs/heads/turk/x"),
        ("GITHUB_REF_NAME", "turk/x"),
    ];
    let out = next(dir.path(), &branch).unwrap();
    assert_eq!(out[1], format!("version=0.40.4-dev.2+{short}.turk-x"));
}

#[test]
fn a_version_that_is_not_major_minor_patch_is_no_build() {
    let dir = released();
    commit(dir.path(), "0.41.0-beta.1", "0.40.3");
    assert_eq!(next(dir.path(), &[MAIN]), None);
}

/// `lint:version` on a branch off `main` at `version` and `stamp`.
fn lint(version: &str, stamp: &str) -> bool {
    lint_on(released(), version, stamp)
}

/// `lint:version` on a branch off `dir`'s main at `version` and `stamp`.
fn lint_on(dir: tempfile::TempDir, version: &str, stamp: &str) -> bool {
    git(dir.path(), &["checkout", "--quiet", "-b", "pr"]);
    commit(dir.path(), version, stamp);
    task(dir.path(), "lint/version", &[("VERSION_BASE", "main")])
        .status
        .success()
}

#[test]
fn a_version_is_kept_or_bumped_once() {
    assert!(lint("0.40.3", "0.40.3"));
    assert!(lint("0.40.4", "0.40.3"));
    assert!(lint("0.41.0", "0.40.3"));
    assert!(lint("1.0.0", "0.40.3"));
    assert!(!lint("0.40.30", "0.40.3"));
    assert!(!lint("0.42.0", "0.40.3"));
}

/// Main at a bump that never released, as after a failed release.
fn pending() -> tempfile::TempDir {
    let dir = released();
    commit(dir.path(), "0.41.0", "0.41.0");
    dir
}

#[test]
fn a_pending_release_is_kept_or_passed_never_undone() {
    assert!(lint_on(pending(), "0.41.0", "0.41.0"));
    assert!(lint_on(pending(), "1.0.0", "0.41.0"));
    assert!(!lint_on(pending(), "0.40.4", "0.41.0"));
    assert!(!lint_on(pending(), "0.40.3", "0.41.0"));
}

/// The options would ship in the next release under the last one's stamp.
#[test]
fn changed_options_need_an_unreleased_version() {
    assert!(!lint("0.40.3", "0.40.3-changed"));
    assert!(lint("0.40.4", "0.40.4"));
}

#[test]
fn changed_options_name_the_version() {
    assert!(lint("0.41.0", "0.41.0"));
    assert!(!lint("0.41.0", "0.40.9"));
}

/// `release:bump` on a branch off main, with a `mise` that sets Cargo.toml
/// to `to` as cargo set-version would; options.lua's stamp after it.
fn bump(stamp: &str, to: &str) -> String {
    let dir = released();
    let path = dir.path();
    git(path, &["checkout", "--quiet", "-b", "pr"]);
    commit(path, "0.40.3", stamp);
    let bin = tempfile::tempdir().expect("scratch folder");
    let mise = bin.path().join("mise");
    std::fs::write(
        &mise,
        format!(
            "#!/usr/bin/env bash\nprintf '[package]\\nname = \"x\"\\nversion = \"{to}\"\\n' >Cargo.toml\n"
        ),
    )
    .expect("write a stand-in");
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&mise, std::fs::Permissions::from_mode(0o755))
        .expect("make it runnable");
    let search = format!(
        "{}:{}",
        bin.path().display(),
        std::env::var("PATH").unwrap()
    );
    let out = task(
        path,
        "release/bump",
        &[
            ("VERSION_BASE", "main"),
            ("usage_part", "minor"),
            ("PATH", &search),
        ],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let options = std::fs::read_to_string(path.join(OPTIONS)).unwrap();
    options.lines().nth(1).unwrap().to_string()
}

#[test]
fn a_bump_stamps_options_only_when_the_branch_changed_them() {
    assert!(bump("0.40.3-changed", "0.41.0").contains("\"0.41.0\""));
    assert!(bump("0.40.3", "0.41.0").contains("\"0.40.3\""));
}
