//! `dawesome update`: install a release channel's build from GitHub releases.
//!
//! Every push to `main` publishes a release, and its tag names its kind:
//! `v0.4.0` is stable, `v0.4.0-beta.1` is beta,
//! and every other build is an alpha, a prerelease of the next version
//! with its commit as build metadata: `v0.4.1-alpha.3+beef3d0` is three
//! commits past `v0.4.0`, and `v0.4.0-beta.1.3+beef3d0` three past beta.1.
//! A manual release run on another branch adds the branch to the metadata,
//! `v0.4.1-alpha.3+beef3d0.turk-one-scope`, and only `--alpha` with its sha or
//! branch installs it. Channels pick by semver precedence, never by date.
//! HTTPS, gzip, and tar are all in the binary,
//! so `update` needs nothing on the machine and a static build stays static.

use std::env;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;

use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::install;
use crate::release::VERSION;

pub mod events;

const RELEASES: &str = "https://api.github.com/repos/grackleclub/dawesome/releases";
const ACCEPT_JSON: &str = "application/vnd.github+json";

/// A token lifts the API's limit from 60 requests an hour per IP to 5,000.
/// The variables are checked in `gh`'s own order, then `gh auth token` asked.
/// It is sent to the API only, never with a download.
const GH: &str = "gh";
const UNAUTHORIZED: u16 = 401;
const USER_AGENT: &str = concat!("dawesome/", env!("CARGO_PKG_VERSION"));

/// GitHub serves at most 100 releases a page.
/// Ten pages bounds the requests until old alphas are pruned.
const PER_PAGE: usize = 100;
const PAGES: usize = 10;

/// Network errors and 5xx responses are retried, waiting 1s then 2s.
const ATTEMPTS: u32 = 3;
const BACKOFF: Duration = Duration::from_secs(1);
const TIMEOUT: Duration = Duration::from_secs(60);
/// Release archives are a few MB; this only stops a runaway response.
const MAX_BYTES: u64 = 256 * 1024 * 1024;

/// Tags are `v` plus semver.
const TAG_PREFIX: char = 'v';
/// An alpha's build metadata is `<sha>` or `<sha>.<branch>`.
const META_SEP: char = '.';
/// An alpha tag carries this many characters of its commit.
const SHA_LEN: usize = 7;
/// `--alpha main` names the highest build from main.
pub const ALPHA_HIGHEST: &str = "main";

/// GitHub's asset digest is `sha256:<hex>`.
const DIGEST_PREFIX: &str = "sha256:";

/// Release assets are `dawesome-<target>.tar.gz`, holding the binary at the root.
const ASSET_PREFIX: &str = "dawesome-";
const ASSET_SUFFIX: &str = ".tar.gz";

/// The target this binary was built for, if the release workflow builds one.
const TARGET: Option<&str> = if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
    Some("x86_64-unknown-linux-gnu")
} else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
    Some("aarch64-apple-darwin")
} else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
    Some("x86_64-pc-windows-msvc")
} else {
    None
};

/// Which builds `update` follows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Channel {
    /// The highest stable release.
    Stable,
    /// The highest stable or beta release.
    Beta,
    /// The highest build from main of any kind,
    /// or the alpha built from a commit or branch.
    Alpha(Option<String>),
}

/// What `update` did.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum Outcome {
    /// The installed build is already the channel's.
    Current { version: String },
    /// The binary at `path` was replaced.
    Installed {
        from: String,
        to: String,
        path: PathBuf,
    },
    /// `--dry-run`: the build was downloaded, verified, and unpacked,
    /// and would replace `path`, even when it is the installed one.
    #[serde(rename = "verified")]
    Checked {
        from: String,
        to: String,
        path: PathBuf,
    },
}

/// `update`'s result, with the sync that followed an install.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Updated {
    #[serde(flatten)]
    pub outcome: Outcome,
    /// none without an install, or without a home folder to sync
    pub sync: Option<Sync>,
}

/// What the new binary's `edit --sync` did to the home folder.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Sync {
    Synced,
    /// it ran and exited with `status`
    Failed {
        status: String,
    },
    NotRun {
        error: String,
    },
}

#[derive(Debug, Deserialize)]
pub(crate) struct Release {
    tag_name: String,
    created_at: String,
    #[serde(default)]
    draft: bool,
    assets: Vec<Asset>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Asset {
    name: String,
    browser_download_url: String,
    /// `sha256:<hex>`, computed by GitHub on upload.
    digest: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Stable,
    Beta,
    Alpha,
}

/// A tag read as semver.
#[derive(Debug)]
struct Tag {
    kind: Kind,
    rank: Rank,
    /// An alpha's commit, the first field of its build metadata.
    sha: String,
    /// A branch build's branch, the second field; empty from main.
    branch: String,
}

/// Semver precedence, then whether the tag is current:
/// an old-style `v0.3.4+beef3d0` ranks just below `v0.3.4`.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Rank(semver::Version, bool);

/// Build metadata marks an alpha; a prerelease without it is a beta.
fn parse(tag: &str) -> Option<Tag> {
    let mut version = semver::Version::parse(tag.strip_prefix(TAG_PREFIX)?).ok()?;
    let meta = std::mem::replace(&mut version.build, semver::BuildMetadata::EMPTY);
    let (sha, branch) = meta.split_once(META_SEP).unwrap_or((&meta, ""));
    let kind = if !meta.is_empty() {
        Kind::Alpha
    } else if version.pre.is_empty() {
        Kind::Stable
    } else {
        Kind::Beta
    };
    let current = meta.is_empty() || alpha_pre(&version.pre);
    Some(Tag {
        kind,
        sha: sha.to_string(),
        branch: branch.to_string(),
        rank: Rank(version, current),
    })
}

/// `alpha.N` after a stable, or `beta.K.N` after a beta.
fn alpha_pre(pre: &semver::Prerelease) -> bool {
    let numeric = |field: &str| !field.is_empty() && field.bytes().all(|b| b.is_ascii_digit());
    let fields: Vec<&str> = pre.split('.').collect();
    match fields.as_slice() {
        ["alpha", n] => numeric(n),
        ["beta", k, n] => numeric(k) && numeric(n),
        _ => false,
    }
}

/// A branch name as release.yml writes it into a tag.
fn clean(branch: &str) -> String {
    branch
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

/// The highest release `keep` accepts; of equal ones the newest,
/// since releases come sorted newest first.
fn highest(releases: &[Release], keep: impl Fn(&Tag) -> bool) -> Option<&Release> {
    releases
        .iter()
        .rev()
        .filter_map(|r| parse(&r.tag_name).filter(&keep).map(|t| (t.rank, r)))
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, r)| r)
}

/// Picks the release a channel installs.
fn pick<'a>(releases: &'a [Release], channel: &Channel) -> Option<&'a Release> {
    match channel {
        Channel::Stable => highest(releases, |t| t.kind == Kind::Stable),
        Channel::Beta => highest(releases, |t| t.kind != Kind::Alpha),
        Channel::Alpha(None) => highest(releases, |t| t.branch.is_empty()),
        Channel::Alpha(Some(of)) => {
            // a longer sha is cut to the tag's length to match
            let prefix = of.get(..SHA_LEN).unwrap_or(of);
            let branch = clean(of);
            highest(releases, |t| {
                t.kind == Kind::Alpha && t.sha.starts_with(prefix)
            })
            .or_else(|| highest(releases, |t| t.kind == Kind::Alpha && t.branch == branch))
        }
    }
}

/// Where `update` finds releases and downloads builds.
pub(crate) trait Source {
    /// Every published release, newest first.
    fn releases(&mut self) -> Result<Vec<Release>, Error>;
    fn download(&mut self, url: &str) -> Result<Vec<u8>, Error>;
}

/// The releases on GitHub.
struct GitHub;

impl Source for GitHub {
    fn releases(&mut self) -> Result<Vec<Release>, Error> {
        releases()
    }

    fn download(&mut self, url: &str) -> Result<Vec<u8>, Error> {
        get(url, &[])
    }
}

/// Installs the channel's build over the running binary,
/// unless it is the installed one already.
/// A dry run downloads, verifies, and unpacks it even then, and stops there.
pub fn run(channel: &Channel, dry_run: bool) -> Result<Outcome, Error> {
    update(&mut GitHub, channel, dry_run, || Ok(install::exe()?))
}

/// [`run`] from `source`, over the binary `exe` names.
pub(crate) fn update(
    source: &mut impl Source,
    channel: &Channel,
    dry_run: bool,
    exe: impl FnOnce() -> Result<PathBuf, Error>,
) -> Result<Outcome, Error> {
    let Some(target) = TARGET else {
        return Err(Error::NoTarget);
    };
    let asset_name = format!("{ASSET_PREFIX}{target}{ASSET_SUFFIX}");

    let releases = source.releases()?;
    let Some(release) = pick(&releases, channel) else {
        return Err(Error::NoRelease {
            channel: channel.clone(),
        });
    };
    let to = release.tag_name.trim_start_matches(TAG_PREFIX).to_string();
    if to == VERSION && !dry_run {
        return Ok(Outcome::Current { version: to });
    }

    let asset = release
        .assets
        .iter()
        .find(|a| a.name == asset_name)
        .ok_or_else(|| Error::NoAsset {
            tag: release.tag_name.clone(),
            asset: asset_name.clone(),
        })?;
    let exe = exe()?;
    let archive = source
        .download(&asset.browser_download_url)
        .map_err(|source| Error::Download {
            asset: asset.name.clone(),
            source: Box::new(source),
        })?;
    verify(asset, &archive)?;
    let binary = unpack(&archive).map_err(|source| Error::Unpack {
        asset: asset.name.clone(),
        source: Box::new(source),
    })?;

    if dry_run {
        return Ok(Outcome::Checked {
            from: VERSION.to_string(),
            to,
            path: exe,
        });
    }
    install::place(&binary, &exe)?;
    Ok(Outcome::Installed {
        from: VERSION.to_string(),
        to,
        path: exe,
    })
}

/// A GitHub token from the environment or `gh`, if there is one.
fn token() -> Option<String> {
    let from_env = crate::env::GITHUB_TOKENS
        .iter()
        .find_map(|var| env::var(var).ok());
    let token = match from_env {
        Some(token) => token,
        None => {
            // gh may be missing or logged out; either way there is no token
            let out = Command::new(GH).args(["auth", "token"]).output().ok()?;
            if !out.status.success() {
                return None;
            }
            String::from_utf8(out.stdout).ok()?
        }
    };
    let token = token.trim();
    (!token.is_empty()).then(|| token.to_string())
}

/// Every published release, newest first.
/// Without a token, or with one GitHub rejects, it warns and asks unauthenticated.
fn releases() -> Result<Vec<Release>, Error> {
    let mut auth = token().map(|t| format!("Bearer {t}"));
    if auth.is_none() {
        events::no_token(&format!(
            "{} or `{GH} auth token`",
            crate::env::GITHUB_TOKENS.join(" or ")
        ));
    }
    let mut all = Vec::new();
    for page in 1..=PAGES {
        let url = format!("{RELEASES}?per_page={PER_PAGE}&page={page}");
        let mut headers = vec![("Accept", ACCEPT_JSON)];
        if let Some(auth) = &auth {
            headers.push(("Authorization", auth));
        }
        let body = match get(&url, &headers) {
            Err(e) if auth.is_some() && status(&e) == Some(UNAUTHORIZED) => {
                events::token_rejected();
                auth = None;
                get(&url, &[("Accept", ACCEPT_JSON)])
            }
            body => body,
        }
        .map_err(|source| Error::List {
            source: Box::new(source),
        })?;
        let releases: Vec<Release> =
            serde_json::from_slice(&body).map_err(|source| Error::ReleaseList { source })?;
        let last = releases.len() < PER_PAGE;
        all.extend(releases.into_iter().filter(|r| !r.draft));
        if last {
            break;
        }
    }
    // ISO 8601 timestamps sort as strings
    all.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(all)
}

/// The HTTP status an error from `get` carries, if it is one.
fn status(e: &Error) -> Option<u16> {
    match e {
        Error::Get {
            source: ureq::Error::StatusCode(code),
            ..
        } => Some(*code),
        _ => None,
    }
}

/// GETs `url` with `headers` over HTTPS only, redirects included,
/// retrying network errors and 5xx responses.
fn get(url: &str, headers: &[(&str, &str)]) -> Result<Vec<u8>, Error> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .user_agent(USER_AGENT)
        .timeout_global(Some(TIMEOUT))
        .build()
        .into();
    let mut wait = BACKOFF;
    let mut attempt = 1;
    loop {
        let mut request = agent.get(url);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        match request.call() {
            Ok(mut response) => {
                return response
                    .body_mut()
                    .with_config()
                    .limit(MAX_BYTES)
                    .read_to_vec()
                    .map_err(|source| Error::Read {
                        url: url.to_string(),
                        source,
                    });
            }
            Err(e) if attempt < ATTEMPTS && retryable(&e) => {
                thread::sleep(wait);
                wait *= 2;
                attempt += 1;
            }
            Err(source) => {
                return Err(Error::Get {
                    url: url.to_string(),
                    source,
                })
            }
        }
    }
}

/// Errors a second try can fix: the network, and the server's own faults.
/// A 4xx, TLS, or limit error fails the same way every time.
fn retryable(e: &ureq::Error) -> bool {
    match e {
        ureq::Error::StatusCode(code) => *code >= 500,
        ureq::Error::Io(_)
        | ureq::Error::Timeout(_)
        | ureq::Error::HostNotFound
        | ureq::Error::ConnectionFailed => true,
        _ => false,
    }
}

/// Checks the download against the digest GitHub recorded on upload.
fn verify(asset: &Asset, bytes: &[u8]) -> Result<(), Error> {
    let want = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix(DIGEST_PREFIX))
        .ok_or_else(|| Error::NoDigest {
            asset: asset.name.clone(),
        })?;
    let got = format!("{:x}", Sha256::digest(bytes));
    if got != want {
        return Err(Error::Digest {
            asset: asset.name.clone(),
            got,
            want: want.to_string(),
        });
    }
    Ok(())
}

/// The binary at the root of a release archive.
/// Release archives hold it as `./dawesome`, or `./dawesome.exe` for Windows; only
/// that entry is read.
fn unpack(archive: &[u8]) -> Result<Vec<u8>, Error> {
    let mut tar = tar::Archive::new(GzDecoder::new(archive));
    for entry in tar.entries()? {
        let mut entry = entry?;
        let path = entry.path()?;
        let at_root = path
            .parent()
            .is_some_and(|p| p == Path::new("") || p == Path::new("."));
        if at_root && path.file_name().is_some_and(|n| n == install::FILE) {
            let mut binary = Vec::new();
            entry.read_to_end(&mut binary)?;
            return Ok(binary);
        }
    }
    Err(Error::NotInArchive)
}

/// Why an update stopped.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    #[error("no release is built for this platform")]
    NoTarget,

    #[error("{}", no_release(channel))]
    NoRelease { channel: Channel },

    #[error("{tag} has no {asset}")]
    NoAsset { tag: String, asset: String },

    #[error("list releases")]
    List {
        #[source]
        source: Box<Error>,
    },

    #[error("read the release list")]
    ReleaseList {
        #[source]
        source: serde_json::Error,
    },

    #[error("GET {url}")]
    Get {
        url: String,
        #[source]
        source: ureq::Error,
    },

    #[error("read {url}")]
    Read {
        url: String,
        #[source]
        source: ureq::Error,
    },

    #[error("download {asset}")]
    Download {
        asset: String,
        #[source]
        source: Box<Error>,
    },

    #[error("{asset} has no sha256 digest")]
    NoDigest { asset: String },

    #[error("{asset} sha256 is {got}, expected {want}")]
    Digest {
        asset: String,
        got: String,
        want: String,
    },

    #[error("unpack {asset}")]
    Unpack {
        asset: String,
        #[source]
        source: Box<Error>,
    },

    #[error("no {} in the archive", install::FILE)]
    NotInArchive,

    #[error(transparent)]
    Archive(#[from] std::io::Error),

    #[error(transparent)]
    Install(#[from] install::Error),
}

fn no_release(channel: &Channel) -> String {
    match channel {
        Channel::Stable => "no stable release".to_string(),
        Channel::Beta => "no stable or beta release".to_string(),
        Channel::Alpha(None) => "no build from main".to_string(),
        Channel::Alpha(Some(of)) => format!("no alpha of {of}"),
    }
}

#[cfg(test)]
mod tests;
