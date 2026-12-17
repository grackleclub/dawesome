use std::io::IsTerminal;
use std::path::PathBuf;

use synth::{install, script, view};

/// `synth install`: copies this binary, and adds its folder to PATH
/// unless told not to.
pub(super) fn install(no_modify_path: bool) -> anyhow::Result<install::InstallReport> {
    let env = install::Env::now()?;
    Ok(install::report(
        &install::install(&env)?,
        !no_modify_path,
        &env,
    )?)
}

/// `synth uninstall`: removes this binary, its PATH line, and with
/// `purge` the folders chosen.
pub(super) fn uninstall(purge: bool, yes: bool) -> anyhow::Result<install::UninstallReport> {
    Ok(match purged(purge, yes)? {
        Some(folders) => install::uninstall(&folders, &install::Env::now()?)?,
        None => install::UninstallReport::default(),
    })
}

/// The folders `uninstall` removes with the binary: with `purge`, each of
/// synth's folders that exists, once the user agrees, or `yes` is set.
/// `None` removes nothing, as when no one at a terminal can answer.
fn purged(purge: bool, yes: bool) -> anyhow::Result<Option<Vec<PathBuf>>> {
    if !purge {
        return Ok(Some(Vec::new()));
    }
    let folders: Vec<PathBuf> = script::folders()
        .into_iter()
        .filter(|folder| folder.symlink_metadata().is_ok())
        .collect();
    if folders.is_empty() || yes {
        return Ok(Some(folders));
    }
    if !std::io::stdin().is_terminal() {
        synth::install::events::folders_kept();
        return Ok(None);
    }
    let chosen = view::prompt::uninstall(
        &folders,
        &mut std::io::stdin().lock(),
        &mut std::io::stderr(),
    )?;
    Ok(match chosen {
        view::prompt::Uninstall::Purge => Some(folders),
        view::prompt::Uninstall::Binary => Some(Vec::new()),
        view::prompt::Uninstall::Nothing => None,
    })
}
