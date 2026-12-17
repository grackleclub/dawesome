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
