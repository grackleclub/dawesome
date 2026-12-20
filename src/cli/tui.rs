use std::path::Path;

use dawesome::log::queue::Queue;
use dawesome::session::{Scenes, Session, Switched};
use dawesome::spec::Severity;
use dawesome::view::report;
use dawesome::view::tui::Exit;
use dawesome::{script, view};

/// `dawesome tui`: plays live from the keyboard until the user quits.
pub(super) fn run(path: Option<&Path>, verbose: bool, queue: Option<Queue>) -> anyhow::Result<()> {
    dawesome::terminal::require()?;
    // the TUI owns the screen; the session and watch report under it, and
    // drop first
    let _hold = view::diagnostics::hold();
    let config = script::config()?;
    super::ready(config.custom.as_deref())?;
    let home = config.custom.as_deref();
    let path = path
        .map(|path| script::scenes::resolve(path, home))
        .transpose()?;
    let gating = super::gating();
    let scenes = Scenes::new(home, path.as_deref())?;
    let mut session = Session::open(path.as_deref(), gating, &config)?.with_scenes(scenes);
    let _watch = config
        .custom
        .clone()
        .map(|home| script::home::Watch::start(home, config.index_poll));
    let notice = script::config_lacking_now()?.map(|_| report::OUTDATED);
    let least = match verbose {
        true => Severity::Debug,
        false => Severity::Info,
    };
    let mut screen = view::tui::Screen::enter(gating, &config.tui, notice, queue, least)?;
    loop {
        let index = match screen.play(&mut session, &config.tui)? {
            Exit::Quit => return Ok(()),
            Exit::Scene(index) => index,
        };
        session = match session.switch(index, gating, &config) {
            Switched::Now(session) => session,
            Switched::Kept(session, error) => {
                screen.error("scene", format!("{:#}", anyhow::Error::from(error)));
                session
            }
            // nothing left to play: the screen goes as this returns, and
            // both errors are reported under it
            Switched::Lost(error, again) => {
                let again = anyhow::Error::from(again);
                return Err(anyhow::Error::from(error).context(format!(
                    "switching scenes: the new one did not open, nor the old one again ({again:#})"
                )));
            }
        };
    }
}
