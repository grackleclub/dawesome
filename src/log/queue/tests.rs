// The logging feature testing itself: the one place a test emits events.
use tracing_subscriber::layer::SubscriberExt;

use super::*;

/// Past the queue's size, an event is dropped and counted; the ones
/// before it arrive in order.
#[test]
fn a_full_queue_drops_and_counts_what_follows() {
    let (layer, mut queue) = queue(2);
    let subscriber = tracing_subscriber::registry().with(layer);
    tracing::subscriber::with_default(subscriber, || {
        tracing::warn!(device = "pads", "first");
        tracing::error!(frames = 512, "second");
        tracing::error!("third");
    });
    let shown: Vec<Severity> = queue.drain().map(|event| event.severity).collect();
    assert_eq!(shown, [Severity::Warn, Severity::Error]);
    assert_eq!(queue.dropped(), 1);
}
