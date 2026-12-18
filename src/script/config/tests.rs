use super::*;
use crate::script::tests::{matches_debug, TempDir};

mod buffer;
mod errors;
mod lacking;
mod lsp;
mod paths;
mod rebuild;
mod streams;
mod values;
mod versions;

/// `path`, a Unix-style absolute path, made absolute on the test host:
/// Windows needs a drive, so `/h` becomes `C:/h` there.
fn abs(path: &str) -> PathBuf {
    match cfg!(windows) {
        true => PathBuf::from(format!("C:{path}")),
        false => PathBuf::from(path),
    }
}

/// An environment value: absolute ones go through [`abs`], relative
/// ones are passed as written.
fn var(value: &str) -> OsString {
    match value.starts_with('/') {
        true => abs(value).into_os_string(),
        false => OsString::from(value),
    }
}

/// A Unix environment with these XDG and HOME values.
fn unix(xdg: Option<&str>, home: Option<&str>) -> Dirs {
    Dirs {
        synth_home: None,
        xdg_config: xdg.map(var),
        xdg_data: xdg.map(var),
        xdg_state: xdg.map(var),
        home: home.map(var),
        appdata: None,
        userprofile: None,
        windows: false,
    }
}

/// A Windows environment with these APPDATA and USERPROFILE values.
fn windows(appdata: Option<&str>, userprofile: Option<&str>) -> Dirs {
    Dirs {
        synth_home: None,
        xdg_config: None,
        xdg_data: None,
        xdg_state: None,
        home: None,
        appdata: appdata.map(var),
        userprofile: userprofile.map(var),
        windows: true,
    }
}

fn at(xdg: Option<&str>, home: Option<&str>) -> Option<PathBuf> {
    let custom = unix(xdg, home).custom().unwrap();
    custom.map(|dir| dir.join(SETTINGS))
}

fn user(source: &str) -> Result<Config, Error> {
    resolve(Some((source, "test")))
}

/// The built-in `version`.
fn built_in() -> semver::Version {
    let lua = lua().unwrap();
    version(&super::built_in(&lua).unwrap(), "test")
        .unwrap()
        .expect("the options list names a version")
}

/// An empty folder for one test.
fn scratch(test: &str) -> TempDir {
    let dir = TempDir::new(&format!("config-{test}"));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn settings(source: &str) -> serde_json::Value {
    serde_json::from_str(source).unwrap()
}

/// `source`, of this release, in a file.
fn current(source: &str) -> String {
    format!(
        "return {{ version = '{}', {source} }}",
        env!("CARGO_PKG_VERSION")
    )
}

/// The error a file out of date wraps, or `error`.
fn inner(error: Error) -> Error {
    match error.kind() {
        ErrorKind::ConfigOutdated { source, .. } => (**source).clone(),
        _ => error,
    }
}

/// The field names on `error`'s path.
fn fields(error: &Error) -> Vec<&str> {
    error
        .path()
        .iter()
        .map(|segment| match segment {
            PathSegment::Field(name) => name.as_str(),
            other => panic!("{other:?}"),
        })
        .collect()
}

fn rebuilt(source: &str) -> String {
    rebuild(source, "test")
        .and_then(|rebuilt| rebuilt.text)
        .unwrap_or_else(|e| panic!("{source}: {e:#}"))
}
