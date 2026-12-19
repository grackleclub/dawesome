use dawesome::log::capture::captured;
use dawesome::spec::Severity;

use super::*;

#[test]
fn started_names_the_version_command_and_platform() {
    let events = captured(|| started("check"));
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
    let events = captured(|| {
        checked(
            std::path::Path::new("scene/lick.lua"),
            1,
            4,
            std::time::Duration::from_micros(12_345),
        );
    });
    assert_eq!(events.len(), 1);
    let event = &events[0];
    assert_eq!(event.severity, Severity::Info);
    assert_eq!(event.target, "check");
    assert_eq!(event.field("path"), Some("scene/lick.lua"));
    assert_eq!(event.field("errors"), Some("1"));
    assert_eq!(event.field("warnings"), Some("4"));
    assert_eq!(event.field("check_ms"), Some("12.345"));
}
