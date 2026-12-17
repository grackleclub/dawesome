use tracing_subscriber::layer::SubscriberExt;

use synth::spec::Severity;

use super::*;

#[test]
fn started_names_the_version_command_and_platform() {
    let (layer, mut queue) = synth::log::queue::queue(4);
    let subscriber = tracing_subscriber::registry().with(layer);
    tracing::subscriber::with_default(subscriber, || started("check"));
    let events: Vec<_> = queue.drain().collect();
    assert_eq!(events.len(), 1);
    let event = &events[0];
    assert_eq!(event.severity, Severity::Info);
    assert_eq!(event.target, "run");
    assert_eq!(event.field("version"), Some(release::VERSION));
    assert_eq!(event.field("command"), Some("check"));
    assert_eq!(event.field("os"), Some(std::env::consts::OS));
    assert_eq!(event.field("arch"), Some(std::env::consts::ARCH));
}
