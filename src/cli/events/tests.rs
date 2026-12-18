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

#[test]
fn checked_names_the_scene_its_counts_and_its_time() {
    let (layer, mut queue) = synth::log::queue::queue(4);
    let subscriber = tracing_subscriber::registry().with(layer);
    tracing::subscriber::with_default(subscriber, || {
        checked(
            std::path::Path::new("scene/lick.lua"),
            1,
            4,
            std::time::Duration::from_micros(12_345),
        );
    });
    let events: Vec<_> = queue.drain().collect();
    assert_eq!(events.len(), 1);
    let event = &events[0];
    assert_eq!(event.severity, Severity::Info);
    assert_eq!(event.target, "check");
    assert_eq!(event.field("path"), Some("scene/lick.lua"));
    assert_eq!(event.field("errors"), Some("1"));
    assert_eq!(event.field("warnings"), Some("4"));
    assert_eq!(event.field("check_ms"), Some("12.345"));
}
