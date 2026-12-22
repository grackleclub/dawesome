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

#[test]
fn settings_names_each_field_by_its_path_and_keeps_its_type() {
    let mut config = dawesome::script::built_in_config().unwrap();
    config.custom = Some(std::path::PathBuf::from("home"));
    config.buffer.size = Some(256);
    config.tui.poll = std::time::Duration::from_micros(16_500);
    let events = captured(|| settings(&config, Some(std::path::Path::new("scene/lick"))));
    assert_eq!(events.len(), 1);
    let event = &events[0];
    assert_eq!(event.severity, Severity::Info);
    assert_eq!(event.target, "run");
    assert_eq!(event.field("buffer.size"), Some("256"));
    assert_eq!(event.field("buffer.fixed"), Some("false"));
    assert_eq!(event.field("tui.poll"), Some("16.5"));
    assert_eq!(event.field("tui.monitor.tuner_low"), Some("25.0"));
    assert_eq!(
        event.field("tui.spectrum.size"),
        Some(&*config.tui.spectrum_size.to_string())
    );
    assert_eq!(event.field("tui.diagnostics.visible"), Some("false"));
    assert_eq!(event.field("log.level"), Some(config.log.level.name()));
    assert_eq!(event.field("home"), Some("home"));
    assert_eq!(event.field("scene"), Some("scene/lick"));
}

#[test]
fn settings_logs_the_platforms_buffer_as_0_and_no_scene_when_none_given() {
    let mut config = dawesome::script::built_in_config().unwrap();
    config.buffer.size = None;
    let events = captured(|| settings(&config, None));
    assert_eq!(events[0].field("buffer.size"), Some("0"));
    assert_eq!(events[0].field("scene"), None);
}
