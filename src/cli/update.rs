use synth::{script, update};

/// `synth update`: installs the channel's build, then syncs `.meta.lua`
/// from the new binary.
pub(super) fn update(channel: update::Channel, dry_run: bool) -> anyhow::Result<update::Outcome> {
    let outcome = update::run(&channel, dry_run)?;
    if let update::Outcome::Installed { path, .. } = &outcome {
        sync_custom(path);
    }
    Ok(outcome)
}

/// After an update, runs `edit --sync` from the new binary at `exe`, so
/// `.meta.lua` has the new build's types. What it writes goes to stderr,
/// since stdout holds the update's result. Only for a home folder that
/// exists; a failure here is reported, but the update itself has
/// succeeded.
fn sync_custom(exe: &std::path::Path) {
    let Ok(Some(dir)) = script::custom_folder() else {
        return;
    };
    if !dir.is_dir() {
        return;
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
    match ran {
        Ok(status) if status.success() => {}
        Ok(status) => synth::update::log::sync_failed(&status.to_string()),
        Err(error) => synth::update::log::sync_not_run(&error.to_string()),
    }
}
