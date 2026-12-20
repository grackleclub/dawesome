use anyhow::Context;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};

use dawesome::diagnostic::{Cli, Diagnostic, Place};
use dawesome::script::sync::Settings as Synced;
use dawesome::view::format::{self, Format};
use dawesome::view::report;
use dawesome::{install, script, view};

/// Writes the `.luarc.json` at `path` so the language server loads the
/// definition files in `folder`, or adds `folder` to one there if the user
/// agrees, or `yes` is set. Otherwise the user is given the line to add.
fn load_definitions(path: &Path, folder: &Path, yes: bool) -> anyhow::Result<report::Luarc> {
    let write = |source: String| {
        std::fs::write(path, source).with_context(|| format!("write {}", path.display()))
    };
    let path_buf = path.to_path_buf();
    let by_hand = || report::Luarc::ByHand {
        path: path_buf.clone(),
        line: script::library_line(folder),
    };
    Ok(match script::luarc(path, folder) {
        Ok(script::Luarc::Loads) => report::Luarc::Loads {
            path: path_buf.clone(),
        },
        Ok(script::Luarc::Missing(source)) => {
            write(source)?;
            report::Luarc::Wrote {
                path: path_buf.clone(),
            }
        }
        Ok(script::Luarc::Lacks(source)) => {
            if yes || ask_luarc()? {
                write(source)?;
                report::Luarc::Added {
                    path: path_buf.clone(),
                    folder: folder.to_path_buf(),
                }
            } else {
                by_hand()
            }
        }
        // the file is the user's to fix; the rest of the command goes on
        Err(error) => {
            let error = anyhow::Error::new(error);
            dawesome::edit::luarc_unreadable(path, &format!("{error:#}"));
            by_hand()
        }
    })
}

/// Whether to add the definitions folder to `.luarc.json`. No one at a
/// terminal to answer is no.
fn ask_luarc() -> anyhow::Result<bool> {
    if !std::io::stdin().is_terminal() {
        return Ok(false);
    }
    Ok(view::prompt::ask(view::prompt::LUARC, false)?)
}

/// `dawesome edit`: prints DAWESOME_HOME, or the file `name` names, or readies
/// the folder and opens one of them in the user's editor. The folder gets
/// the stock files when dawesome creates it, settings.lua, and a `.luarc.json`
/// that loads `.meta.lua`; `settings` is reported once saved. With `sync`,
/// the folder is brought up to date and nothing opens, or with `dry_run`
/// only said what would change; false when it left a problem for the user.
pub(super) fn edit(
    name: Option<&Path>,
    print_path: bool,
    sync: bool,
    dry_run: bool,
    format: Format,
) -> anyhow::Result<bool> {
    let dir = script::custom_folder()?
        .context("no DAWESOME_HOME: set it, XDG_DATA_HOME, or HOME, or APPDATA on Windows")?;
    let settings = dir.join(script::SETTINGS);
    let opens_settings =
        name.is_some_and(|name| name.with_extension("lua") == Path::new(script::SETTINGS));
    let target = |dir: &Path| -> anyhow::Result<PathBuf> {
        Ok(match name {
            None => dir.to_path_buf(),
            Some(_) if opens_settings => settings.clone(),
            Some(name) => script::scenes::resolve(name, Some(dir))?,
        })
    };
    if print_path {
        format::print(
            &report::EditPath {
                path: target(&dir)?,
            },
            format,
        )?;
        return Ok(true);
    }
    let mut problems = Vec::new();
    let mut files: Vec<_>;
    if sync {
        let synced = script::sync::sync(&dir, dry_run)?;
        files = synced
            .added
            .into_iter()
            .map(report::FileChange::added)
            .chain(
                synced
                    .replaced
                    .into_iter()
                    .map(report::FileChange::replaced),
            )
            .chain(synced.removed.into_iter().map(report::FileChange::removed))
            .collect();
        problems.extend(synced.kept.iter().map(stock_kept));
        let mut options = Vec::new();
        let not_rewritten = |reason: &script::sync::Refusal, help: &str| {
            Diagnostic::from(Cli::SettingsNotRewritten {
                reason: refusal_shown(reason),
                cause: install::chain(reason),
            })
            .with_help(help)
        };
        match synced.settings {
            Synced::Added => files.push(report::FileChange::added(script::SETTINGS.to_string())),
            Synced::Rewrote { added } => {
                files.push(report::FileChange::updated(script::SETTINGS.to_string()));
                if !dry_run {
                    problems.push(Diagnostic::from(Cli::SettingsRewritten {
                        added: added.len(),
                    }));
                }
                options = added;
            }
            Synced::Kept { dropped } => {
                problems.extend(dropped.iter().map(|d| dropped_key(&settings, d)));
            }
            Synced::Refused { reason } => {
                problems.push(not_rewritten(&reason, Fix::of(&reason).help()));
            }
            Synced::Current => {}
        }
        if dry_run {
            let plan = report::SyncPlan {
                location: install::tilde(&dir),
                path: dir,
                files,
                options,
            };
            format::print(&plan, format)?;
            return Ok(reported(&problems));
        }
    } else {
        files = script::home::ready(&dir)?
            .into_iter()
            .map(report::FileChange::added)
            .collect();
    }
    let target = target(&dir)?;
    // sync writes settings.lua itself, or leaves it for the user
    if !sync && !settings.exists() {
        std::fs::write(&settings, script::config_template()?)
            .with_context(|| format!("write {}", settings.display()))?;
        files.push(report::FileChange::added(script::SETTINGS.to_string()));
    }
    let mut custom = report::Custom {
        location: install::tilde(&dir),
        path: dir,
        files,
        luarc: None,
        settings: None,
    };
    // the list comes first, so the question after it reads on its own
    if format == Format::Pretty {
        format::print(&custom, format)?;
    }
    let meta = Path::new(script::home::META);
    custom.luarc = Some(load_definitions(
        &custom.path.join(".luarc.json"),
        meta,
        false,
    )?);
    if let (Format::Pretty, Some(luarc)) = (format, &custom.luarc) {
        format::print_text(&luarc.file_line())?;
    }
    if !sync {
        // a settings.lua that does not load opens all the same, unwatched
        let _watch = script::config()
            .ok()
            .map(|config| script::home::Watch::start(custom.path.clone(), config.index_poll));
        open_in_editor(&target, &custom.path)?;
    }
    if opens_settings {
        // saved as written; the next start reports the same error
        let config = script::config()?;
        custom.settings = Some(report::ConfigReport::new(Some(&settings), &config));
    }
    match (format, &custom.settings) {
        (Format::Pretty, Some(settings)) => format::print(settings, format)?,
        (Format::Pretty, None) => {}
        _ => format::print(&custom, format)?,
    }
    Ok(reported(&problems))
}

/// Reports `problems`; whether none is an error.
fn reported(problems: &[Diagnostic]) -> bool {
    dawesome::diagnostic::report(problems);
    !problems
        .iter()
        .any(|d| d.severity == dawesome::spec::Severity::Error)
}

/// `kept`, a stock file sync left as the user has it.
fn stock_kept(kept: &script::sync::Kept) -> Diagnostic {
    use script::sync::Reason;
    let path = kept.path.clone();
    let notice = match kept.reason {
        Reason::Edited => Cli::StockEdited { path },
        Reason::Dropped => Cli::StockDropped { path },
        Reason::Unrecorded => Cli::StockUnrecorded { path },
    };
    let diagnostic = Diagnostic::from(notice).with_item(&kept.path);
    match kept.reason {
        Reason::Dropped => diagnostic,
        Reason::Edited | Reason::Unrecorded => diagnostic.with_help(format!(
            "{} (takes stock; yours kept as {}.bak)",
            script::restore(&kept.path),
            kept.path
        )),
    }
}

/// `dropped`, a key in `settings` this version has no option for.
fn dropped_key(settings: &Path, dropped: &script::sync::Dropped) -> Diagnostic {
    let field = dropped.key.rsplit('.').next().map(str::to_string);
    Diagnostic::from(Cli::SettingDropped {
        key: dropped.key.clone(),
    })
    .with_help("dawesome edit settings (move or remove it by hand, then dawesome edit --sync)")
    .placed(
        Place {
            file: settings.display().to_string(),
            line: dropped.line,
            field,
            call: None,
        },
        "no such option",
    )
}

/// `dawesome edit --restore`: writes back the stock version of the file `name`
/// names, or of every stock file when `name` is empty, in the home folder
/// `dir`, shown as `location`. `replace` is asked once, with every file
/// that differs from stock, whether to replace them; each one replaced is
/// kept beside it as `name.lua.bak`. With `dry`, asks nothing and writes
/// nothing, and says what replacing would do.
pub(super) fn restore(
    dir: PathBuf,
    location: String,
    name: &str,
    dry: bool,
    replace: impl FnOnce(&[&str]) -> anyhow::Result<bool>,
) -> anyhow::Result<report::Custom> {
    use script::home::{self, record::Record, Restored};

    let paths: Vec<&'static str> = match name {
        "" => home::STOCK.iter().map(|(path, _)| *path).collect(),
        name => vec![home::stock_path(name).with_context(|| format!("no stock file {name}"))?],
    };
    let mut differ = Vec::new();
    for &path in &paths {
        if home::differs(&dir, path)? {
            differ.push(path);
        }
    }
    differ.sort_unstable();
    let replace = dry || differ.is_empty() || replace(&differ)?;
    // a home with no record gets one from its first sync
    let found = Record::read(&dir)?;
    let mut record = found.clone().unwrap_or_default();
    let mut files = Vec::new();
    for path in paths {
        let change = match home::restore(&dir, path, &mut record, dry, || replace)? {
            Some(Restored::Written) => report::FileChange::added(path.to_string()),
            Some(Restored::Replaced) => report::FileChange::replaced(path.to_string()),
            Some(Restored::Kept) => report::FileChange::kept(path.to_string()),
            None => continue,
        };
        files.push(change);
    }
    if !dry && found.is_some() {
        record.write(&dir)?;
    }
    Ok(report::Custom {
        location,
        path: dir,
        files,
        luarc: None,
        settings: None,
    })
}

/// Whether to replace the stock files at `paths`, which differ from stock:
/// yes with `yes`, no off a terminal, else as the user answers, once.
pub(super) fn ask_replace(yes: bool, paths: &[&str]) -> anyhow::Result<bool> {
    if yes {
        return Ok(true);
    }
    if !std::io::stdin().is_terminal() {
        dawesome::edit::files_kept(paths);
        return Ok(false);
    }
    let question = match paths {
        [path] => view::prompt::restore(path),
        paths => view::prompt::restore_all(paths),
    };
    Ok(view::prompt::ask(&question, false)?)
}

/// Opens `path`, a file or a folder, in the user's editor and waits for
/// it, first saying which editor and why. The editor runs in `dir`, so its
/// relative paths, file finders, and shell commands start there.
fn open_in_editor(path: &Path, dir: &Path) -> anyhow::Result<()> {
    let var = |name: &str| std::env::var(name).ok();
    // a settings.lua that does not load still opens, in the next editor
    let setting = script::config()
        .map(|config| config.editor)
        .unwrap_or_default();
    let (command, source) = editor(
        var(dawesome::env::VISUAL),
        var(dawesome::env::EDITOR),
        setting,
        var(dawesome::env::TERM_PROGRAM),
        cfg!(windows),
    );
    let (program, args) = command.split_first().context("empty editor command")?;
    let shown = command.join(" ");
    dawesome::edit::opening(&shown, source.reason());
    // a terminal editor owns the screen until it exits
    let _hold = view::diagnostics::hold();
    let status = std::process::Command::new(program)
        .args(args)
        .arg(path)
        .current_dir(dir)
        .status()
        .with_context(|| format!("run {shown}"))?;
    anyhow::ensure!(status.success(), "{shown} exited with {status}");
    Ok(())
}

/// Where the editor command came from.
#[derive(Debug, PartialEq)]
pub(super) enum EditorSource {
    Visual,
    Editor,
    Setting,
    VsCode,
    Fallback,
}

impl EditorSource {
    pub(super) fn reason(&self) -> &'static str {
        match self {
            Self::Visual => dawesome::env::VISUAL,
            Self::Editor => dawesome::env::EDITOR,
            Self::Setting => "editor in settings.lua",
            Self::VsCode => "TERM_PROGRAM=vscode",
            Self::Fallback => "VISUAL and EDITOR unset",
        }
    }
}

/// `$VISUAL`, else `$EDITOR`, else settings.lua's `editor`, else
/// `code --wait` in VS Code's terminal, which sets neither variable, else
/// `notepad` on Windows, which has no `vi`, else `vi`. Each is split on
/// whitespace so a value like `code --wait` passes its flag. An empty
/// value counts as unset.
pub(super) fn editor(
    visual: Option<String>,
    editor: Option<String>,
    setting: Vec<String>,
    term_program: Option<String>,
    windows: bool,
) -> (Vec<String>, EditorSource) {
    let split =
        |value: &str| -> Vec<String> { value.split_whitespace().map(str::to_string).collect() };
    let from_env = [
        (visual, EditorSource::Visual),
        (editor, EditorSource::Editor),
    ]
    .into_iter()
    .filter_map(|(value, source)| Some((split(&value?), source)))
    .find(|(command, _)| !command.is_empty());
    if let Some(found) = from_env {
        return found;
    }
    if !setting.is_empty() {
        return (setting, EditorSource::Setting);
    }
    if term_program.as_deref() == Some("vscode") {
        return (split("code --wait"), EditorSource::VsCode);
    }
    let fallback = if windows { "notepad" } else { "vi" };
    (split(fallback), EditorSource::Fallback)
}

/// `refusal` as stderr shows it: a Lua error as `settings.lua:N: message`,
/// without the chunk name or traceback the log keeps.
fn refusal_shown(refusal: &script::sync::Refusal) -> String {
    use script::sync::Refusal;
    let (Refusal::Invalid(error) | Refusal::Broken(error)) = refusal else {
        return refusal.to_string();
    };
    let shown = match error.kind() {
        script::ErrorKind::Run { source, .. } => {
            let lua = script::Error::from(source.clone());
            match lua.at().and_then(|at| at.line) {
                Some(line) => format!("{}:{line}: {}", script::SETTINGS, lua.unplaced()),
                None => lua.unplaced(),
            }
        }
        _ => install::chain(error),
    };
    format!("{refusal}: {shown}")
}

/// What a person does about a settings.lua sync would not rewrite.
#[derive(Debug, PartialEq, Eq)]
enum Fix {
    /// it does not load: mend it, then sync again
    Repair,
    /// it loads, but cannot be written again: add the options by hand
    ByHand,
    /// it cannot be written
    Writable,
}

impl Fix {
    fn of(refusal: &script::sync::Refusal) -> Self {
        use script::sync::Refusal;
        match refusal {
            Refusal::Invalid(_) => Self::Repair,
            Refusal::Unwritable => Self::Writable,
            _ => Self::ByHand,
        }
    }

    fn help(&self) -> &'static str {
        match self {
            Self::Repair => "dawesome edit settings (fix it, then dawesome edit --sync)",
            Self::ByHand => "dawesome edit settings (add the newer options by hand)",
            Self::Writable => "make it writable, then dawesome edit --sync",
        }
    }
}

#[cfg(test)]
mod tests;
