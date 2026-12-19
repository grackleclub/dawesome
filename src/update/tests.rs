use super::*;

/// Releases newest first, as `releases` returns them.
fn list(tags: &[&str]) -> Vec<Release> {
    tags.iter()
        .enumerate()
        .map(|(i, tag)| Release {
            tag_name: (*tag).to_string(),
            created_at: format!("2026-11-{:02}T00:00:00Z", 30 - i),
            draft: false,
            assets: Vec::new(),
        })
        .collect()
}

fn picked(tags: &[&str], channel: Channel) -> Option<String> {
    pick(&list(tags), &channel).map(|r| r.tag_name.clone())
}

#[test]
fn kinds() {
    assert_eq!(kind("v0.4.0"), Some(Kind::Stable));
    assert_eq!(kind("v0.4.0-beta.1"), Some(Kind::Beta));
    assert_eq!(kind("v0.3.4+beef3d0"), Some(Kind::Dev));
    assert_eq!(kind("v0.4.0-beta.1+beef3d0"), Some(Kind::Dev));
    assert_eq!(kind("nightly"), None);
}

#[test]
fn stable_skips_prereleases() {
    let tags = ["v0.4.0-beta.1+aaaaaaa", "v0.4.0-beta.1", "v0.3.4"];
    assert_eq!(picked(&tags, Channel::Stable).as_deref(), Some("v0.3.4"));
}

#[test]
fn beta_newer_than_stable() {
    let tags = ["v0.4.0-beta.1+aaaaaaa", "v0.4.0-beta.1", "v0.3.4"];
    assert_eq!(
        picked(&tags, Channel::Beta).as_deref(),
        Some("v0.4.0-beta.1")
    );
}

#[test]
fn beta_falls_back_to_dev() {
    let tags = ["v0.4.0+bbbbbbb", "v0.4.0", "v0.4.0-beta.1", "v0.3.4"];
    assert_eq!(
        picked(&tags, Channel::Beta).as_deref(),
        Some("v0.4.0+bbbbbbb")
    );
}

#[test]
fn dev_newest_or_by_sha() {
    let tags = ["v0.3.4+bbbbbbb", "v0.3.4+aaaaaaa", "v0.3.4"];
    assert_eq!(
        picked(&tags, Channel::Dev(None)).as_deref(),
        Some("v0.3.4+bbbbbbb")
    );
    let sha = Some("aaaaaaa0123456789".to_string());
    assert_eq!(
        picked(&tags, Channel::Dev(sha)).as_deref(),
        Some("v0.3.4+aaaaaaa")
    );
    let sha = Some("ccc".to_string());
    assert_eq!(picked(&tags, Channel::Dev(sha)), None);
}

#[test]
fn digest() {
    // `printf dawesome | sha256sum`
    let sum = "sha256:cc86493bb2d29aebc69faf420d89a5ee38248bcfb8ddb9582f86fdc471848975";
    let asset = |digest: Option<&str>| Asset {
        name: "a.tar.gz".to_string(),
        browser_download_url: String::new(),
        digest: digest.map(str::to_string),
    };
    assert!(verify(&asset(Some(sum)), b"dawesome").is_ok());
    assert!(matches!(
        verify(&asset(Some(sum)), b"dawesome!"),
        Err(Error::Digest { .. })
    ));
    assert!(matches!(
        verify(&asset(None), b"dawesome"),
        Err(Error::NoDigest { .. })
    ));
}

/// A gzipped tar holding each `(path, contents)`, as the release workflow
/// packs it with `tar -czf … -C pkg .`.
fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
    let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut tar = tar::Builder::new(gz);
    for (path, data) in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o755);
        header.set_cksum();
        tar.append_data(&mut header, path, *data).unwrap();
    }
    tar.into_inner().unwrap().finish().unwrap()
}

#[test]
fn unpack_reads_the_root_binary() {
    // the platform's own name: dawesome, or dawesome.exe on Windows
    let nested = format!("./nested/{}", install::FILE);
    let root = format!("./{}", install::FILE);
    let files: [(&str, &[u8]); 3] = [
        ("./LICENSE", b"gpl"),
        (&nested, b"wrong"),
        (&root, b"binary"),
    ];
    assert_eq!(unpack(&archive(&files)).unwrap(), b"binary");
    assert_eq!(
        unpack(&archive(&[(install::FILE, b"bare")])).unwrap(),
        b"bare"
    );
    assert!(matches!(
        unpack(&archive(&[("./LICENSE", b"gpl")])),
        Err(Error::NotInArchive)
    ));
    assert!(unpack(b"not gzip").is_err());
}

#[test]
fn nothing_to_pick() {
    assert_eq!(picked(&["v0.3.4"], Channel::Dev(None)), None);
    assert_eq!(picked(&[], Channel::Stable), None);
}

/// The releases in `tests/fixtures/update/releases.json`, and each build
/// they link to: `binary` packed for this platform, under any URL.
struct Fake {
    releases: Vec<Release>,
    archive: Vec<u8>,
    downloads: Vec<String>,
}

impl Fake {
    fn new(binary: &[u8]) -> Self {
        let archive = archive(&[(install::FILE, binary)]);
        let asset = format!("{ASSET_PREFIX}{}{ASSET_SUFFIX}", TARGET.unwrap_or("none"));
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/update/releases.json"
        );
        let json = std::fs::read_to_string(path)
            .unwrap()
            .replace("{asset}", &asset)
            .replace("{digest}", &format!("{:x}", Sha256::digest(&archive)))
            .replace("{version}", VERSION);
        let releases: Vec<Release> = serde_json::from_str(&json).unwrap();
        Self {
            releases: releases.into_iter().filter(|r| !r.draft).collect(),
            archive,
            downloads: Vec::new(),
        }
    }
}

impl Source for Fake {
    fn releases(&mut self) -> Result<Vec<Release>, Error> {
        Ok(std::mem::take(&mut self.releases))
    }

    fn download(&mut self, url: &str) -> Result<Vec<u8>, Error> {
        self.downloads.push(url.to_string());
        Ok(self.archive.clone())
    }
}

/// `update` from the fixture over a scratch `dawesome`: the outcome, what
/// the binary holds after, the fake, and the binary's path.
fn updated(channel: Channel, dry_run: bool) -> (Result<Outcome, Error>, Vec<u8>, Fake, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let exe = dir.path().join(install::FILE);
    std::fs::write(&exe, b"old").unwrap();
    let mut fake = Fake::new(b"new");
    let outcome = update(&mut fake, &channel, dry_run, || Ok(exe.clone()));
    let now = std::fs::read(&exe).unwrap();
    (outcome, now, fake, exe)
}

#[test]
fn a_newer_build_replaces_the_binary() {
    if TARGET.is_none() {
        return;
    }
    let (outcome, now, fake, exe) = updated(Channel::Beta, false);
    assert_eq!(
        outcome.unwrap(),
        Outcome::Installed {
            from: VERSION.to_string(),
            to: "99.0.0-beta.1".to_string(),
            path: exe,
        }
    );
    assert_eq!(now, b"new");
    assert_eq!(fake.downloads, ["https://downloads.invalid/beta.tar.gz"]);
}

#[test]
fn a_dry_run_verifies_and_replaces_nothing() {
    if TARGET.is_none() {
        return;
    }
    let (outcome, now, _, exe) = updated(Channel::Beta, true);
    assert_eq!(
        outcome.unwrap(),
        Outcome::Checked {
            from: VERSION.to_string(),
            to: "99.0.0-beta.1".to_string(),
            path: exe,
        }
    );
    assert_eq!(now, b"old");
}

#[test]
fn the_installed_build_downloads_nothing() {
    if TARGET.is_none() {
        return;
    }
    let (outcome, now, fake, _) = updated(Channel::Stable, false);
    assert_eq!(
        outcome.unwrap(),
        Outcome::Current {
            version: VERSION.to_string()
        }
    );
    assert_eq!(now, b"old");
    assert!(fake.downloads.is_empty());
}

#[test]
fn a_build_that_fails_its_digest_replaces_nothing() {
    if TARGET.is_none() {
        return;
    }
    let (outcome, now, _, _) = updated(Channel::Dev(None), false);
    assert!(matches!(outcome, Err(Error::Digest { .. })), "{outcome:?}");
    assert_eq!(now, b"old");
}

#[test]
fn a_release_without_this_platforms_build_is_named() {
    if TARGET.is_none() {
        return;
    }
    let (outcome, ..) = updated(Channel::Dev(Some("def5678".to_string())), false);
    assert!(
        matches!(&outcome, Err(Error::NoAsset { tag, .. }) if tag == "v97.0.0+def5678"),
        "{outcome:?}"
    );
}
