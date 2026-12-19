use dawesome::log::capture::captured_with;

use super::*;

/// The targets of the events stderr keeps from a run's start and an
/// ordinary info event.
fn kept(verbose: bool) -> Vec<String> {
    let shown = shown(verbose, &Commands::Doctor);
    captured_with(leveled(&shown), || {
        events::started("doctor");
        tracing::info!(target: "home", "other");
    })
    .into_iter()
    .map(|event| event.target)
    .collect()
}

#[test]
fn the_start_is_shown_only_when_verbose() {
    assert_eq!(kept(false), ["home"]);
    assert_eq!(kept(true), [events::TARGET, "home"]);
}

/// The targets of the events stderr shows from an ordinary info event and
/// a diagnostic.
fn on_screen(verbose: bool) -> Vec<String> {
    use tracing_subscriber::filter::filter_fn;
    let filter = filter_fn(move |meta| on_stderr(meta, verbose));
    captured_with(filter, || {
        tracing::info!(target: "home", "other");
        tracing::warn!(target: dawesome::diagnostic::events::TARGET, "drawn already");
    })
    .into_iter()
    .map(|event| event.target)
    .collect()
}

#[test]
fn without_verbose_nothing_logs_to_stderr() {
    assert_eq!(on_screen(false), Vec::<String>::new());
}

#[test]
fn with_verbose_diagnostics_are_not_shown_twice() {
    assert_eq!(on_screen(true), ["home"]);
}

#[test]
fn with_verbose_drawn_events_are_not_shown_twice() {
    use tracing_subscriber::filter::filter_fn;
    let filter = filter_fn(move |meta| on_stderr(meta, true));
    let events = captured_with(filter, || {
        dawesome::script::home::events::stock_missing("wave/sine.lua", "x", "y");
    });
    assert_eq!(events.len(), 0);
}
