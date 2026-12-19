//! `dawesome install` and `dawesome uninstall`: put the running binary on PATH,
//! or take it off. `update` swaps binaries with the same `place`.

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The binary's name, without the platform's executable suffix.
pub(crate) const BIN: &str = "dawesome";

/// The binary's file name, installed and inside release archives.
#[cfg(windows)]
pub(crate) const FILE: &str = "dawesome.exe";
#[cfg(not(windows))]
pub(crate) const FILE: &str = "dawesome";

use crate::env::{HOME, PATH, SHELL, USERPROFILE, XDG_BIN_HOME, XDG_CONFIG_HOME};

pub mod events;

/// The XDG spec's user bin directory, under `$HOME`.
const LOCAL_BIN: [&str; 2] = [".local", "bin"];

/// What `install` did.
#[derive(Debug)]
pub enum Installed {
    /// The running binary is the installed one.
    Already(PathBuf),
    /// The running binary was copied here.
    Copied(PathBuf),
}

/// The shell whose profile puts the install folder on PATH.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Shell {
    Zsh,
    Bash,
    Fish,
    /// PowerShell, which `install.ps1` runs in.
    Windows,
    /// Any other Unix shell; dawesome does not edit its profile.
    Other,
}

/// The user's shell, from `$SHELL`; on Windows, PowerShell.
fn shell(var: Option<&OsStr>, windows: bool) -> Shell {
    if windows {
        return Shell::Windows;
    }
    match var
        .map(Path::new)
        .and_then(Path::file_name)
        .and_then(OsStr::to_str)
    {
        Some("zsh") => Shell::Zsh,
        Some("bash") => Shell::Bash,
        Some("fish") => Shell::Fish,
        _ => Shell::Other,
    }
}

/// Where `install` puts its folder on PATH.
#[derive(Debug, PartialEq)]
enum Target {
    /// a shell profile
    Profile(PathBuf),
    /// the Windows user PATH
    UserPath,
    /// nothing dawesome can edit
    Unknown,
}

/// How to put the install folder on PATH for good.
#[derive(Debug, PartialEq)]
struct Fix {
    /// the target, for messages
    name: String,
    target: Target,
    /// the profile's line, or on Windows the user PATH entry
    line: String,
    /// for the user to run instead
    command: String,
}

/// How to put `dir` on PATH for `shell`.
/// macOS terminals open login shells, which read `.bash_profile`;
/// every zsh reads `.zshenv`, scripts included.
fn fix(dir: &Path, shell: Shell, macos: bool, home: Option<&Path>, config: Option<&Path>) -> Fix {
    let dir = dir.display().to_string();
    if shell == Shell::Windows {
        let quoted = ps_quote(&dir);
        return Fix {
            name: "your user PATH".to_owned(),
            target: Target::UserPath,
            command: format!(
                "[Environment]::SetEnvironmentVariable('Path', \
                 [Environment]::GetEnvironmentVariable('Path','User') + ';{quoted}', 'User')"
            ),
            line: dir,
        };
    }
    let quoted = sh_double(&dir);
    let guard =
        format!(r#"case ":$PATH:" in *":{quoted}:"*) ;; *) export PATH="{quoted}:$PATH" ;; esac"#);
    let (profile, line, command): (&[&str], _, _) = match shell {
        Shell::Zsh => (&[".zshenv"], guard, None),
        Shell::Bash if macos => (&[".bash_profile"], guard, None),
        Shell::Bash => (&[".bashrc"], guard, None),
        Shell::Fish => {
            let add = format!("fish_add_path {}", fish_quote(&dir));
            (&["fish", "config.fish"], add.clone(), Some(add))
        }
        Shell::Windows | Shell::Other => (&[".profile"], guard, None),
    };
    let base = match (shell, config.filter(|c| c.is_absolute())) {
        (Shell::Fish, Some(config)) => Some(config.to_path_buf()),
        (Shell::Fish, None) => home.map(|home| home.join(".config")),
        _ => home.map(Path::to_path_buf),
    };
    let path = base.map(|base| profile.iter().fold(base, |path, part| path.join(part)));
    let name = match &path {
        Some(path) => location(path, home, false),
        None => format!("~/{}", profile.join("/")),
    };
    // some shells' echo rewrites backslashes
    let command =
        command.unwrap_or_else(|| format!("printf '%s\\n' {} >> {name}", sh_single(&line)));
    let target = match shell {
        Shell::Other => Target::Unknown,
        _ => path.map_or(Target::Unknown, Target::Profile),
    };
    Fix {
        name,
        target,
        line,
        command,
    }
}

/// `text` for inside sh double quotes.
fn sh_double(text: &str) -> String {
    text.chars().fold(String::new(), |mut out, c| {
        if matches!(c, '\\' | '"' | '$' | '`') {
            out.push('\\');
        }
        out.push(c);
        out
    })
}

/// `text` as one sh word, single-quoted.
fn sh_single(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// `text` as one fish word.
fn fish_quote(text: &str) -> String {
    if text
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "/._-+,@%:~".contains(c))
    {
        return text.to_owned();
    }
    format!("'{}'", text.replace('\\', r"\\").replace('\'', r"\'"))
}

/// `text` inside PowerShell single quotes.
fn ps_quote(text: &str) -> String {
    text.replace('\'', "''")
}

/// `dir` as the user would type it, from this process's HOME.
pub fn tilde(dir: &Path) -> String {
    location(dir, absolute(HOME).as_deref(), cfg!(windows))
}

/// `dir` as the user would type it, with `~` on Unix.
pub(crate) fn location(dir: &Path, home: Option<&Path>, windows: bool) -> String {
    match home.filter(|_| !windows).map(|home| dir.strip_prefix(home)) {
        Some(Ok(rest)) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(Ok(rest)) => {
            let parts: Vec<_> = rest.iter().map(OsStr::to_string_lossy).collect();
            format!("~/{}", parts.join("/"))
        }
        _ => dir.display().to_string(),
    }
}

/// Puts the install folder on PATH as `fix` says.
fn add(fix: &Fix) -> Result<(), Error> {
    match &fix.target {
        Target::Profile(path) => append(path, &fix.line),
        Target::UserPath => {
            let dir = ps_quote(&fix.line);
            powershell(&format!(
                "$p = [Environment]::GetEnvironmentVariable('Path','User'); \
                 if (($p -split ';') -notcontains '{dir}') {{ \
                 [Environment]::SetEnvironmentVariable('Path', \
                 (@($p, '{dir}') | Where-Object {{ $_ }}) -join ';', 'User') }}"
            ))
            .map(drop)
        }
        Target::Unknown => Err(Error::NoProfile),
    }
}

/// What `uninstall` did to PATH.
#[derive(Debug)]
enum Restore {
    Removed,
    /// install never added it
    Absent,
    /// left alone, for this reason
    Kept(Kept),
}

/// Why `uninstall` left PATH alone.
#[derive(Debug, thiserror::Error)]
enum Kept {
    #[error("no shell profile dawesome can edit")]
    NoProfile,
    #[error("{}", chain(.0))]
    Powershell(Error),
    #[error("cannot read {file}: {source}")]
    Read {
        file: String,
        source: std::io::Error,
    },
    #[error("cannot write {file}: {source}")]
    Write {
        file: String,
        source: std::io::Error,
    },
    #[error("{file} names {dir} only in lines dawesome did not write")]
    NotWritten { file: String, dir: String },
}

/// Removes exactly what install would add now; anything else stays.
fn restore(fix: &Fix, dir: &str) -> Restore {
    let path = match &fix.target {
        Target::Profile(path) => path,
        Target::Unknown => return Restore::Kept(Kept::NoProfile),
        Target::UserPath => {
            let dir = ps_quote(dir);
            return match powershell(&format!(
                "$p = @([Environment]::GetEnvironmentVariable('Path','User') -split ';'); \
                 if ($p -ccontains '{dir}') {{ \
                 [Environment]::SetEnvironmentVariable('Path', \
                 (@($p | Where-Object {{ $_ -cne '{dir}' }}) -join ';'), 'User'); 'removed' }}"
            )) {
                Ok(out) if out.trim() == "removed" => Restore::Removed,
                Ok(_) => Restore::Absent,
                Err(e) => Restore::Kept(Kept::Powershell(e)),
            };
        }
    };
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Restore::Absent,
        Err(source) => {
            return Restore::Kept(Kept::Read {
                file: fix.name.clone(),
                source,
            })
        }
    };
    match without(&text, &fix.line) {
        Some(kept) => match fs::write(path, kept) {
            Ok(()) => Restore::Removed,
            Err(source) => Restore::Kept(Kept::Write {
                file: fix.name.clone(),
                source,
            }),
        },
        None if text.contains(dir) => Restore::Kept(Kept::NotWritten {
            file: fix.name.clone(),
            dir: dir.to_string(),
        }),
        None => Restore::Absent,
    }
}

/// Runs `script` in Windows PowerShell; returns its output.
fn powershell(script: &str) -> Result<String, Error> {
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .map_err(|source| Error::Powershell { source })?;
    if !out.status.success() {
        return Err(Error::PowershellFailed {
            status: out.status,
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Appends `line` to `path` unless it is already there.
fn append(path: &Path, line: &str) -> Result<(), Error> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(Error::io("read", path)(e)),
    };
    if text.lines().any(|l| l.trim() == line) {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(Error::io("create", parent))?;
    }
    // no final newline stays none, so `without` can undo it exactly
    let added = match text.is_empty() || text.ends_with('\n') {
        true => format!("{line}\n"),
        false => format!("\n{line}"),
    };
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(Error::io("open", path))?;
    file.write_all(added.as_bytes())
        .map_err(Error::io("write", path))
}

/// `text` without what `append` added for `line`, if it is there.
fn without(text: &str, line: &str) -> Option<String> {
    let whole = format!("{line}\n");
    let mut at = 0;
    for part in text.split_inclusive('\n') {
        if part == whole {
            return Some(format!("{}{}", &text[..at], &text[at + part.len()..]));
        }
        at += part.len();
    }
    if text == line {
        return Some(String::new());
    }
    text.strip_suffix(&format!("\n{line}")).map(str::to_owned)
}

/// What `install` did, as `dawesome install` prints it.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct InstallReport {
    /// the installed binary
    pub path: PathBuf,
    pub on_path: bool,
    /// the profile, or on Windows the user PATH, that now adds the folder
    pub added_to: Option<String>,
    /// for the user to run, when the folder is not on PATH and was not added
    pub fix: Option<String>,
    /// the command that starts playing
    pub launch: String,
    /// the folder, shortened to `~` under HOME
    #[serde(skip)]
    pub location: String,
}

/// Adds the folder to PATH by `fix` if `modify`, and says what happened.
/// The launch hint is a full path until `on_path`, since a profile change
/// reaches only new shells.
fn tell(
    path: &Path,
    location: &str,
    on_path: bool,
    fix: Option<&Fix>,
    modify: bool,
) -> Result<InstallReport, Error> {
    let (mut added_to, mut command) = (None, None);
    if let Some(fix) = fix {
        if modify && fix.target != Target::Unknown {
            add(fix).map_err(|source| Error::AddToPath {
                location: location.to_string(),
                profile: fix.name.clone(),
                source: Box::new(source),
            })?;
            added_to = Some(fix.name.clone());
        } else {
            command = Some(fix.command.clone());
        }
    }
    let launch = match on_path {
        true => format!("{BIN} tui"),
        false => format!("{location}/{BIN} tui"),
    };
    Ok(InstallReport {
        path: path.to_path_buf(),
        on_path,
        added_to,
        fix: command,
        launch,
        location: location.to_owned(),
    })
}

/// What install and uninstall read from the machine, resolved once.
#[derive(Debug, Clone)]
pub struct Env {
    /// the running binary
    pub exe: PathBuf,
    /// where the binary is installed; none without a home folder
    pub bin: Option<PathBuf>,
    pub home: Option<PathBuf>,
    /// `XDG_CONFIG_HOME`, where fish keeps its profile
    pub config: Option<PathBuf>,
    shell: Shell,
    macos: bool,
    windows: bool,
    /// the folders on PATH
    pub path: Vec<PathBuf>,
}

impl Env {
    /// This process's environment.
    pub fn now() -> Result<Self, Error> {
        let windows = cfg!(windows);
        Ok(Self {
            exe: exe()?,
            bin: bin_dir_now().ok(),
            home: absolute(HOME),
            config: absolute(XDG_CONFIG_HOME),
            shell: shell(env::var_os(SHELL).as_deref(), windows),
            macos: cfg!(target_os = "macos"),
            windows,
            path: env::var_os(PATH)
                .map(|path| env::split_paths(&path).collect())
                .unwrap_or_default(),
        })
    }

    /// A Unix machine whose shell is zsh, for tests.
    #[cfg(test)]
    pub(crate) fn zsh(exe: PathBuf, bin: PathBuf, home: PathBuf) -> Self {
        Self {
            exe,
            bin: Some(bin),
            home: Some(home),
            config: None,
            shell: Shell::Zsh,
            macos: false,
            windows: false,
            path: Vec::new(),
        }
    }

    /// `dir` as the user would type it, with `~` on Unix.
    pub fn tilde(&self, dir: &Path) -> String {
        location(dir, self.home.as_deref(), self.windows)
    }

    /// How install puts `dir` on PATH.
    fn fix(&self, dir: &Path) -> Fix {
        fix(
            dir,
            self.shell,
            self.macos,
            self.home.as_deref(),
            self.config.as_deref(),
        )
    }
}

/// Adds the install folder to PATH if `modify`, and reports what happened.
pub fn report(installed: &Installed, modify: bool, env: &Env) -> Result<InstallReport, Error> {
    let (to, copied) = match installed {
        Installed::Already(to) => (to, false),
        Installed::Copied(to) => (to, true),
    };
    let dir = to.parent().unwrap_or(to);
    let on_path = env.path.iter().any(|d| d == dir);
    let fix = (copied && !on_path).then(|| env.fix(dir));
    tell(to, &env.tilde(dir), on_path, fix.as_ref(), modify)
}

/// The running binary, resolved through symlinks,
/// so a symlink on PATH acts on the file it points to.
pub(crate) fn exe() -> Result<PathBuf, Error> {
    env::current_exe()
        .and_then(fs::canonicalize)
        .map_err(|source| Error::Exe { source })
}

/// `$XDG_BIN_HOME`, else `~/.local/bin`, where `~` is `HOME`, or on
/// Windows, which does not set `HOME`, `USERPROFILE`.
/// The XDG spec names only `~/.local/bin`; `XDG_BIN_HOME` is not in it,
/// but installers such as uv honor it, uv uses the same folder on Windows,
/// and the spec ignores relative paths.
fn bin_dir(
    xdg: Option<OsString>,
    home: Option<OsString>,
    userprofile: Option<OsString>,
    windows: bool,
) -> Option<PathBuf> {
    let absolute = |value: Option<OsString>| value.map(PathBuf::from).filter(|p| p.is_absolute());
    absolute(xdg).or_else(|| {
        let home = absolute(home).or_else(|| windows.then(|| absolute(userprofile)).flatten())?;
        Some(LOCAL_BIN.iter().fold(home, |dir, part| dir.join(part)))
    })
}

/// The user's bin directory, from this process's environment.
fn bin_dir_now() -> Result<PathBuf, Error> {
    let Some(dir) = bin_dir(
        env::var_os(XDG_BIN_HOME),
        env::var_os(HOME),
        env::var_os(USERPROFILE),
        cfg!(windows),
    ) else {
        return Err(Error::NoBinDir);
    };
    Ok(dir)
}

/// Copies the running binary into the user's bin directory.
pub fn install(env: &Env) -> Result<Installed, Error> {
    let exe = &env.exe;
    let dir = env.bin.as_ref().ok_or(Error::NoBinDir)?;
    let to = dir.join(FILE);
    if fs::canonicalize(&to).is_ok_and(|installed| installed == *exe) {
        return Ok(Installed::Already(to));
    }
    fs::create_dir_all(dir).map_err(Error::io("create", dir))?;
    let binary = fs::read(exe).map_err(Error::io("read", exe))?;
    place(&binary, &to)?;
    Ok(Installed::Copied(to))
}

/// What `uninstall` removed, as `dawesome uninstall` prints it.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct UninstallReport {
    /// `None` when nothing was removed
    pub binary: Option<PathBuf>,
    /// the PATH line taken out of a profile
    pub unpath: Option<Unpath>,
    pub folders: Vec<PathBuf>,
    /// folders that could not be removed; each is named on stderr
    pub not_removed: Vec<PathBuf>,
}

/// The install folder taken off PATH, and where.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Unpath {
    pub dir: PathBuf,
    pub profile: String,
    /// the folder, shortened to `~` under HOME
    #[serde(skip)]
    pub location: String,
}

/// Removes this binary, its PATH line, and the folders in `purge`.
pub fn uninstall(purge: &[PathBuf], env: &Env) -> Result<UninstallReport, Error> {
    let exe = env.exe.clone();
    remove_running(&exe).map_err(Error::io("remove", &exe))?;
    remove_old(&exe);
    let unpath = unpath(env);
    let (folders, not_removed) = remove_folders(purge);
    Ok(UninstallReport {
        binary: Some(exe),
        unpath,
        folders,
        not_removed,
    })
}

/// Undoes install's PATH change, or says why not.
fn unpath(env: &Env) -> Option<Unpath> {
    let Some(dir) = env.bin.clone() else {
        events::path_not_restored(&chain(&Error::NoBinDir));
        return None;
    };
    let fix = env.fix(&dir);
    match restore(&fix, &dir.display().to_string()) {
        Restore::Removed => Some(Unpath {
            location: env.tilde(&dir),
            dir,
            profile: fix.name,
        }),
        Restore::Absent => None,
        Restore::Kept(reason) => {
            events::path_not_restored(&reason.to_string());
            None
        }
    }
}

/// Removes each folder and everything in it: those removed, then those
/// that failed. A missing one is skipped; one that fails does not stop
/// the rest.
fn remove_folders(folders: &[PathBuf]) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let (mut removed, mut failed) = (Vec::new(), Vec::new());
    for folder in folders {
        match fs::remove_dir_all(folder) {
            Ok(()) => removed.push(folder.clone()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                events::not_removed(folder, &e.to_string());
                failed.push(folder.clone());
            }
        }
    }
    (removed, failed)
}

/// An environment variable's path, when it is absolute.
pub(crate) fn absolute(var: &str) -> Option<PathBuf> {
    env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

/// Unix deletes a running binary; the process keeps its inode until exit.
#[cfg(not(windows))]
fn remove_running(exe: &Path) -> std::io::Result<()> {
    fs::remove_file(exe)
}

/// Windows refuses to delete a running `.exe` but lets it be renamed. It
/// moves into the temp folder, which Windows cleans, or, when that is on
/// another drive a rename cannot cross, to `dawesome.exe.old` beside it, which
/// the next install or update removes.
#[cfg(windows)]
fn remove_running(exe: &Path) -> std::io::Result<()> {
    let temp = env::temp_dir().join(format!("{BIN}-{}.exe.old", std::process::id()));
    fs::rename(exe, &temp).or_else(|_| fs::rename(exe, exe.with_extension("exe.old")))
}

/// Writes `binary` beside `to` and renames it over `to`.
/// A rename within one directory is atomic. On Unix a running binary keeps
/// its old inode, so a process that replaces itself is unaffected.
pub(crate) fn place(binary: &[u8], to: &Path) -> Result<(), Error> {
    let staged = to.with_file_name(format!(".{BIN}-{}.tmp", std::process::id()));
    fs::write(&staged, binary).map_err(Error::io("write", &staged))?;
    let result = executable(&staged)
        .and_then(|()| set_aside(to))
        .and_then(|()| fs::rename(&staged, to));
    if let Err(e) = result {
        let _ = fs::remove_file(&staged);
        return Err(Error::io("replace", to)(e));
    }
    Ok(())
}

#[cfg(unix)]
fn executable(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
}

/// Windows has no executable bit: the `.exe` name is what makes it run.
#[cfg(not(unix))]
fn executable(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

/// Nothing to do on Unix, where a rename replaces a running binary.
#[cfg(not(windows))]
fn set_aside(_to: &Path) -> std::io::Result<()> {
    Ok(())
}

#[cfg(not(windows))]
fn remove_old(_exe: &Path) {}

/// Windows refuses to replace a running `.exe` but lets it be renamed, so
/// the old one moves to `dawesome.exe.old` first.
#[cfg(windows)]
fn set_aside(to: &Path) -> std::io::Result<()> {
    remove_old(to);
    match fs::rename(to, to.with_extension("exe.old")) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

/// Removes old copies that earlier runs set aside, beside `exe` or in the
/// temp folder, once nothing runs from them; one still running stays until
/// a later run.
#[cfg(windows)]
fn remove_old(exe: &Path) {
    let _ = fs::remove_file(exe.with_extension("exe.old"));
    if let Ok(entries) = fs::read_dir(env::temp_dir()) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with(&format!("{BIN}-")) && name.ends_with(".exe.old") {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

/// Why install or uninstall stopped.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    #[error("find the running binary")]
    Exe {
        #[source]
        source: std::io::Error,
    },

    #[error("none of {XDG_BIN_HOME}, {HOME} or {USERPROFILE} is an absolute path")]
    NoBinDir,

    #[error("{action} {}", path.display())]
    Io {
        action: &'static str,
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("no profile to add to")]
    NoProfile,

    #[error("add {location} to {profile}")]
    AddToPath {
        location: String,
        profile: String,
        #[source]
        source: Box<Error>,
    },

    #[error("run powershell")]
    Powershell {
        #[source]
        source: std::io::Error,
    },

    #[error("powershell exited with {status}: {stderr}")]
    PowershellFailed {
        status: std::process::ExitStatus,
        stderr: String,
    },

    #[error("{failed} folders not removed")]
    FoldersNotRemoved { failed: usize },

    /// Printing what install did failed.
    #[error(transparent)]
    Output(#[from] std::io::Error),
}

impl Error {
    fn io<'a>(action: &'static str, path: &'a Path) -> impl FnOnce(std::io::Error) -> Self + 'a {
        move |source| Self::Io {
            action,
            path: path.to_path_buf(),
            source,
        }
    }
}

/// `error` and each of its sources, as `a: b: c`.
pub fn chain(error: &dyn std::error::Error) -> String {
    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        text.push_str(&format!(": {cause}"));
        source = cause.source();
    }
    text
}

#[cfg(test)]
mod tests;
