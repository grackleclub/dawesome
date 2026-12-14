// alone in its binary: tracing caches each callsite's interest process-wide,
// so a test on another thread can leave these events unwanted
use synth::spec::Severity;
use tracing_subscriber::layer::SubscriberExt;

/// Each event arrives with its level and fields; past the queue's size
/// they are dropped and counted.
#[test]
fn events_queue_then_drop_and_count() {
    let (layer, mut queue) = synth::log::queue::queue(2);
    let subscriber = tracing_subscriber::registry().with(layer);
    tracing::subscriber::with_default(subscriber, || {
        tracing::warn!(device = "pads", "midi device not found");
        tracing::debug!(frames = 512, "input.audio unread");
        tracing::error!("lost");
    });
    let shown: Vec<_> = queue
        .drain()
        .map(|event| (event.severity, event.text))
        .collect();
    assert_eq!(
        shown,
        [
            (
                Severity::Warn,
                "midi device not found device=pads".to_string()
            ),
            (Severity::Debug, "input.audio unread frames=512".to_string()),
        ]
    );
    assert_eq!(queue.dropped(), 1);
}
