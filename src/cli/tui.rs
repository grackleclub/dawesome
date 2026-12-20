use std::path::Path;

use dawesome::log::queue::Queue;
use dawesome::session::Session;
use dawesome::spec::Severity;
use dawesome::view::report;
use dawesome::{script, view};

/// `dawesome tui`: plays live from the keyboard until the user quits.
pub(super) fn run(path: Option<&Path>, verbose: bool, queue: Option<Queue>) -> anyhow::Result<()> {
    dawesome::terminal::require()?;
    // the TUI owns the screen; the session and watch report under it, and
    // drop first
    let _hold = view::diagnostics::hold();
    let config = script::config()?;
    super::ready(config.custom.as_deref())?;
    let path = path
        .map(|path| script::scenes::resolve(path, config.custom.as_deref()))
        .transpose()?;
    let least = match verbose {
        true => Severity::Debug,
        false => Severity::Info,
    };
    let mut session = Session::open(path.as_deref(), super::gating(), &config, least)?;
    let _watch = config
        .custom
        .clone()
        .map(|home| script::home::Watch::start(home, config.index_poll));
    let notice = script::config_lacking_now()?.map(|_| report::OUTDATED);
    view::tui::run(&mut session, &config.tui, notice, queue, least)?;
    Ok(())
}
