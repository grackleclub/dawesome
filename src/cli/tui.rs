use std::path::Path;

use dawesome::log::queue::Queue;
use dawesome::session::{Persisted, Scenes, Session, Switched};
use dawesome::spec::Severity;
use dawesome::view::report;
use dawesome::view::tui::Exit;
use dawesome::{script, view};

/// `dawesome tui`: plays live from the keyboard until the user quits.
pub(super) fn run(
    path: Option<&Path>,
    buffer: Option<u32>,
    verbose: bool,
    queue: Option<Queue>,
) -> anyhow::Result<()> {
    dawesome::terminal::require()?;
    // the TUI owns the screen; the session and watch report under it, and
    // drop first
    let _hold = view::diagnostics::hold();
    let config = super::config(buffer)?;
    super::ready(config.custom.as_deref())?;
    let home = config.custom.as_deref();
    let path = path
        .map(|path| script::scenes::resolve(path, home))
        .transpose()?;
    let least = match verbose {
        true => Severity::Debug,
        false => Severity::Info,
    };
    let gating = super::gating();
    let scenes = Scenes::new(home, path.as_deref())?;
    let first = Persisted::first(&config.tui, least);
    let mut session = Session::open(path.as_deref(), gating, &config, first)?.with_scenes(scenes);
    let _watch = config
        .custom
        .clone()
        .map(|home| script::home::Watch::start(home, config.index_poll));
    let notice = script::config_lacking_now()?.map(|_| report::OUTDATED);
    let mut screen = view::tui::Screen::enter(gating, &config.tui, notice, queue, least)?;
    // a scene that fails to load stays out, its error in the log; a device
    // that fails to reopen ends the TUI with its error
    while let Exit::Scene(index) = screen.play(&mut session, &config.tui)? {
        session = match session.switch(index, gating, &config)? {
            Switched::Now(session) => session,
            Switched::Kept(session, error) => {
                screen.error("scene", format!("{:#}", anyhow::Error::from(error)));
                session
            }
        };
    }
    Ok(())
}
