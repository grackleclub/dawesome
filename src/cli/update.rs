use synth::{script, update};

/// `synth update`: installs the channel's build, then syncs `.meta.lua`
/// from the new binary.
pub(super) fn update(channel: update::Channel, dry_run: bool) -> anyhow::Result<update::Updated> {
    let outcome = update::run(&channel, dry_run)?;
    let sync = match &outcome {
        update::Outcome::Installed { path, .. } => sync_custom(path),
        _ => None,
    };
    Ok(update::Updated { outcome, sync })
}

/// After an update, runs `edit --sync` from the new binary at `exe`, so
/// `.meta.lua` has the new build's types. What it writes goes to stderr,
/// since stdout holds the update's result. Only for a home folder that
/// exists; a failure here is reported, but the update itself has
/// succeeded.
fn sync_custom(exe: &std::path::Path) -> Option<update::Sync> {
    let Ok(Some(dir)) = script::custom_folder() else {
        return None;
    };
    if !dir.is_dir() {
        return None;
    }
    // current_exe would name the replaced binary, which Linux reports as
    // deleted
    let ran = std::process::Command::new(exe)
        .args(["edit", "--sync"])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            if let Some(mut out) = child.stdout.take() {
                std::io::copy(&mut out, &mut std::io::stderr())?;
            }
            child.wait()
        });
    Some(match ran {
        Ok(status) if status.success() => update::Sync::Synced,
        Ok(status) => {
            let status = status.to_string();
            update::events::sync_failed(&status);
            update::Sync::Failed { status }
        }
        Err(error) => {
            let error = error.to_string();
            update::events::sync_not_run(&error);
            update::Sync::NotRun { error }
        }
    })
}
