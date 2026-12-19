use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use anyhow::Context;
use dawesome::diagnostic::Diagnostic;
use dawesome::script;
use dawesome::spec::Severity;
use dawesome::view::{diagnostics, format, report};

/// A file to check: a scene, or a preset of the folder it is in.
struct File {
    path: PathBuf,
    folder: Option<&'static str>,
}

/// What `dawesome check` was asked to check.
enum Target {
    /// one scene, reported on its own
    Scene(PathBuf),
    /// every file of a folder, or of the whole home folder
    Files(Vec<File>),
}

/// How `dawesome check` runs, as its flags set it.
pub(super) struct Options {
    pub(super) rate: u32,
    pub(super) report: bool,
    pub(super) strict: bool,
    pub(super) format: format::Format,
    pub(super) verbose: bool,
}

/// `dawesome check`: bakes each file `path` names and reports them. Every
/// file is checked, each up to its first error. Fails on an error, and
/// with `strict` on a warning too.
pub(super) fn run(path: Option<&Path>, options: &Options) -> anyhow::Result<ExitCode> {
    let Options {
        rate,
        report,
        strict,
        format,
        verbose,
    } = *options;
    let started = Instant::now();
    // what it finds before any file loads, so a failure keeps it
    let mut found = Vec::new();
    let (config, target) = match prepare(path, &mut found) {
        Ok(prepared) => prepared,
        Err(error) => {
            found.extend(dawesome::diagnostic::from_error(&error));
            dawesome::diagnostic::report(&found);
            let (errors, warnings) = diagnostics::count(&found);
            let path = path.unwrap_or(Path::new(""));
            super::events::checked(path, errors, warnings, started.elapsed());
            return Ok(ExitCode::FAILURE);
        }
    };
    let least = match verbose {
        true => Severity::Debug,
        false => Severity::Info,
    };
    let (files, one) = match target {
        Target::Scene(path) => (vec![File { path, folder: None }], true),
        Target::Files(files) => (files, false),
    };
    let mut checks = Vec::new();
    let mut finished = Vec::new();
    // what came before any file counts toward the first, as for one scene
    let mut first = 0;
    for file in &files {
        let started = Instant::now();
        match load(file, rate, &config) {
            Ok(scene) => {
                checks.push(report::Check::new(&file.path, &scene, rate, least));
                found.extend(dawesome::diagnostic::scene(&scene));
            }
            Err(error) => found.extend(dawesome::diagnostic::from_error(&error.into())),
        }
        let (errors, warnings) = diagnostics::count(&found[first..]);
        first = found.len();
        finished.push((&file.path, errors, warnings, started.elapsed()));
    }
    if report || format != format::Format::Pretty {
        match (one, checks.first()) {
            (true, Some(check)) => format::print(check, format)?,
            (true, None) => {}
            (false, _) => format::print(&report::Checks { checks }, format)?,
        }
    }
    dawesome::diagnostic::report_in(&found, files.len());
    for (path, errors, warnings, took) in finished {
        super::events::checked(path, errors, warnings, took);
    }
    let (errors, warnings) = diagnostics::count(&found);
    Ok(match errors > 0 || (strict && warnings > 0) {
        true => ExitCode::FAILURE,
        false => ExitCode::SUCCESS,
    })
}

/// The settings, and the files `path` names.
/// What it finds on the way goes in `found`.
fn prepare(
    path: Option<&Path>,
    found: &mut Vec<Diagnostic>,
) -> anyhow::Result<(dawesome::spec::Config, Target)> {
    let config = script::config()?;
    super::ready(config.custom.as_deref())?;
    if let Some(lacking) = script::config_lacking_now()? {
        found.push(dawesome::log::notice::outdated(&lacking));
    }
    let home = config.custom.as_deref();
    let target = match path {
        None => Target::Files(every(home.context(super::NO_HOME)?)?),
        Some(path) => match folder(path, home) {
            Some(dir) => Target::Files(files(&dir)?),
            None => Target::Scene(script::scenes::resolve(path, home)?),
        },
    };
    Ok((config, target))
}

/// The folder `path` names, as given or in `home`.
fn folder(path: &Path, home: Option<&Path>) -> Option<PathBuf> {
    if path.is_dir() {
        return Some(path.to_path_buf());
    }
    home.filter(|_| path.is_relative())
        .map(|home| home.join(path))
        .filter(|dir| dir.is_dir())
}

/// Every scene in `home`, then every preset, folder by folder.
fn every(home: &Path) -> anyhow::Result<Vec<File>> {
    let mut out = files(&home.join(script::scenes::DIR))?;
    for folder in script::home::FOLDERS {
        out.extend(files(&home.join(folder))?);
    }
    Ok(out)
}

/// The files of `dir`, sorted: presets when it is named for a preset
/// folder, else scenes.
fn files(dir: &Path) -> anyhow::Result<Vec<File>> {
    let name = dir.file_name().and_then(|name| name.to_str());
    let folder = script::home::FOLDERS
        .into_iter()
        .find(|folder| Some(*folder) == name);
    let (Some(folder), Some(parent)) = (folder, dir.parent()) else {
        let names = script::scenes::names(dir)?;
        return Ok(names
            .into_iter()
            .map(|name| File {
                path: dir.join(format!("{name}.lua")),
                folder: None,
            })
            .collect());
    };
    let names = script::home::names(Some(parent), folder);
    Ok(names
        .into_iter()
        .map(|name| {
            let file = dir.join(format!("{name}.lua"));
            let path = match file.is_file() {
                true => file,
                false => dir.join(name).join("init.lua"),
            };
            File {
                path,
                folder: Some(folder),
            }
        })
        .collect())
}

fn load(
    file: &File,
    rate: u32,
    config: &dawesome::spec::Config,
) -> Result<dawesome::spec::Scene, script::Error> {
    let custom = config.custom.as_deref();
    let started = Instant::now();
    let scene = match file.folder {
        None => script::load(&file.path, rate, custom, config),
        Some(folder) => script::load_preset(&file.path, folder, rate, custom, config),
    }?;
    script::log::loaded(&file.path, started.elapsed());
    Ok(scene)
}
