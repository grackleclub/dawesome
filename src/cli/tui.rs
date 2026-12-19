use std::path::Path;

use synth::log::queue::Queue;
use synth::session::Session;
use synth::spec::Severity;
use synth::view::report;
use synth::{script, view};

/// `synth tui`: plays live from the keyboard until the user quits.
pub(super) fn run(path: Option<&Path>, verbose: bool, queue: Option<Queue>) -> anyhow::Result<()> {
    synth::terminal::require()?;
    // the TUI owns the screen; the session and watch report under it, and
    // drop first
    let _hold = view::diagnostics::hold();
    let config = script::config()?;
    super::ready(config.custom.as_deref())?;
    let path = path
        .map(|path| script::scenes::resolve(path, config.custom.as_deref()))
        .transpose()?;
    let mut session = Session::open(path.as_deref(), super::gating(), &config)?;
    let _watch = config
        .custom
        .clone()
        .map(|home| script::home::Watch::start(home, config.index_poll));
    let notice = script::config_lacking_now()?.map(|_| report::OUTDATED);
    let least = match verbose {
        true => Severity::Debug,
        false => Severity::Info,
    };
    view::tui::run(&mut session, &config.tui, notice, queue, least)?;
    Ok(())
}
