use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::Layer;

use super::*;

/// The targets of the events stderr keeps from a run's start and an
/// ordinary info event.
fn kept(verbose: bool) -> Vec<String> {
    let (layer, mut queue) = synth::log::queue::queue(4);
    let shown = shown(verbose, &Commands::Doctor);
    let subscriber = tracing_subscriber::registry().with(layer.with_filter(leveled(&shown)));
    tracing::subscriber::with_default(subscriber, || {
        events::started("doctor");
        tracing::info!(target: "home", "other");
    });
    queue.drain().map(|event| event.target).collect()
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
    let (layer, mut queue) = synth::log::queue::queue(4);
    let filter = filter_fn(move |meta| on_stderr(meta, verbose));
    let subscriber = tracing_subscriber::registry().with(layer.with_filter(filter));
    tracing::subscriber::with_default(subscriber, || {
        tracing::info!(target: "home", "other");
        tracing::warn!(target: synth::diagnostic::events::TARGET, "drawn already");
    });
    queue.drain().map(|event| event.target).collect()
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
    let (layer, mut queue) = synth::log::queue::queue(4);
    let filter = filter_fn(move |meta| on_stderr(meta, true));
    let subscriber = tracing_subscriber::registry().with(layer.with_filter(filter));
    tracing::subscriber::with_default(subscriber, || {
        synth::script::home::events::stock_missing("wave/sine.lua", "x", "y");
    });
    assert_eq!(queue.drain().count(), 0);
}
