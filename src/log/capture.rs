//! Test support, called only from tests: the events a piece of code
//! raises, captured.

use tracing_subscriber::layer::{Filter, SubscriberExt};
use tracing_subscriber::{Layer, Registry};

use super::queue::{queue, Event};

/// Runs `emit` under `subscriber` alone. A callsite first reached with no
/// subscriber, as by a test on another thread, caches a "never" that would
/// hide its events: a global default that takes everything stops that from
/// now on, and the cache is rebuilt for what came before.
pub fn under<S>(subscriber: S, emit: impl FnOnce())
where
    S: tracing::Subscriber + Send + Sync + 'static,
{
    static GLOBAL: std::sync::Once = std::sync::Once::new();
    GLOBAL.call_once(|| {
        // another global default is as good
        let _ = tracing::subscriber::set_global_default(Registry::default());
    });
    tracing::subscriber::with_default(subscriber, || {
        tracing::callsite::rebuild_interest_cache();
        emit();
    });
}

/// Every event `emit` raises.
pub fn captured(emit: impl FnOnce()) -> Vec<Event> {
    captured_with(tracing_subscriber::filter::filter_fn(|_| true), emit)
}

/// Every event `emit` raises that `filter` lets through.
pub fn captured_with<F>(filter: F, emit: impl FnOnce()) -> Vec<Event>
where
    F: Filter<Registry> + Send + Sync + 'static,
{
    let (layer, mut queue) = queue(1024);
    under(
        tracing_subscriber::registry().with(layer.with_filter(filter)),
        emit,
    );
    queue.drain().collect()
}
