// The logging feature testing itself: the one place a test emits events.
use tracing_subscriber::layer::SubscriberExt;

use super::*;

/// Past the queue's size, an event is dropped and counted; the ones
/// before it arrive in order.
#[test]
fn a_full_queue_drops_and_counts_what_follows() {
    let (layer, mut queue) = queue(2);
    crate::log::capture::under(tracing_subscriber::registry().with(layer), || {
        tracing::warn!(device = "pads", "first");
        tracing::error!(frames = 512, "second");
        tracing::error!("third");
    });
    let shown: Vec<Severity> = queue.drain().map(|event| event.severity).collect();
    assert_eq!(shown, [Severity::Warn, Severity::Error]);
    assert_eq!(queue.dropped(), 1);
}

/// The counts are taken before the bounded queue, so a full one never
/// undercounts; info is not counted.
#[test]
fn counts_survive_a_full_queue() {
    let (layer, queue) = queue(1);
    crate::log::capture::under(tracing_subscriber::registry().with(layer), || {
        for _ in 0..5 {
            tracing::warn!(target: "output.audio", "tee dropped");
        }
        tracing::error!(target: "output.audio", "underrun");
        tracing::info!(target: "output.audio", "played");
    });
    assert_eq!(queue.counts(), Counts { warn: 5, error: 1 });
    assert!(queue.dropped() >= 5);
}

#[test]
fn an_alert_field_marks_an_event() {
    let (layer, mut queue) = queue(4);
    crate::log::capture::under(tracing_subscriber::registry().with(layer), || {
        tracing::error!(target: "output.audio", alert = true, "underrun");
        tracing::warn!(target: "output.audio", "tee dropped");
    });
    let alerts: Vec<bool> = queue.drain().map(|e| e.alert()).collect();
    assert_eq!(alerts, [true, false]);
}
