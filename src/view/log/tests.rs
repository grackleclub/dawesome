use std::io;
use std::sync::{Arc, Mutex};

use tracing_subscriber::layer::SubscriberExt;

use super::{line, local, toml, Pretty};
use crate::log::read::{synth, Entry};
use crossterm::style::Stylize;
use jiff::tz::{Offset, TimeZone};

/// Shared bytes the log layer writes into.
#[derive(Clone, Default)]
struct Written(Arc<Mutex<Vec<u8>>>);

impl io::Write for Written {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The lines `emit` writes through synth's own log layer.
pub(crate) fn logged(emit: impl FnOnce()) -> Vec<String> {
    let written = Written::default();
    let writer = written.clone();
    let subscriber = tracing_subscriber::registry().with(crate::log::layer(move || writer.clone()));
    tracing::subscriber::with_default(subscriber, emit);
    let bytes = written.0.lock().unwrap().clone();
    let text = String::from_utf8(bytes).unwrap();
    text.lines().map(str::to_string).collect()
}

fn underrun() -> Entry {
    let logged = logged(|| {
        tracing::warn!(target: "output.audio", frames = 512, device = "hw:0", "underrun");
    });
    synth(&logged[0]).unwrap()
}

fn pane() -> Pretty<'static> {
    Pretty {
        time: "10:00:00.000",
        level: "WARN",
        source: None,
        message: "underrun",
        fields: vec![("frames", "512"), ("device", "hw:0")],
    }
}

fn text(pretty: &Pretty, wrap: bool) -> String {
    pretty
        .pieces(wrap)
        .into_iter()
        .map(|(text, _)| text)
        .collect()
}

#[test]
fn an_event_reads_as_time_level_message_then_fields() {
    assert_eq!(
        text(&pane(), false),
        "10:00:00.000  WARN underrun frames=512 device=hw:0"
    );
}

#[test]
fn wrapped_fields_go_one_per_line() {
    assert_eq!(
        text(&pane(), true),
        "10:00:00.000  WARN underrun\n\
         \x20                  frames=512\n\
         \x20                  device=hw:0"
    );
}

#[test]
fn toml_is_one_event_table_per_entry() {
    let table = toml(&underrun());
    assert!(table.starts_with("[[event]]\n"), "{table}");
    let parsed: ::toml::Table = ::toml::from_str(&table).unwrap();
    let event = &parsed["event"][0];
    assert_eq!(event["source"].as_str(), Some("synth"));
    assert_eq!(event["target"].as_str(), Some("output.audio"));
    assert_eq!(event["fields"]["frames"].as_integer(), Some(512));
}

/// An entry from `source`; synth's carry the target `output.audio`.
fn entry(source: &str, level: &str) -> Entry {
    let mut fields = serde_json::Map::new();
    fields.insert("CODE_FUNC".to_string(), "get_avail".into());
    Entry {
        // 2026-12-15T19:20:55.715123Z
        time: 1_797_362_455_715_123,
        level: level.to_string(),
        source: source.to_string(),
        target: (source == "synth").then(|| "output.audio".to_string()),
        message: "underrun".to_string(),
        fields,
    }
}

fn plain(text: &str) -> String {
    let mut plain = String::new();
    let mut escape = false;
    for c in text.chars() {
        match (escape, c) {
            (_, '\x1b') => escape = true,
            (true, 'm') => escape = false,
            (true, _) => {}
            (false, c) => plain.push(c),
        }
    }
    plain
}

#[test]
fn the_time_is_local_to_the_microsecond() {
    let time = entry("synth", "INFO").time;
    assert_eq!(local(time, &TimeZone::UTC), "19:20:55.715123");
    let pacific = TimeZone::fixed(Offset::constant(-8));
    assert_eq!(local(time, &pacific), "11:20:55.715123");
}

#[test]
fn every_source_is_padded_to_the_column() {
    let width = "pipewire-pulse".len();
    let synth_line = plain(&line(&entry("synth", "INFO"), width, &TimeZone::UTC));
    let kernel_line = plain(&line(&entry("kernel", "ERROR"), width, &TimeZone::UTC));
    assert_eq!(
        synth_line,
        "19:20:55.715123  INFO output.audio   underrun CODE_FUNC=get_avail"
    );
    assert_eq!(
        kernel_line, "19:20:55.715123 ERROR kernel         underrun",
        "outside fields are JSON's"
    );
}

#[test]
fn synth_targets_are_uncoloured_and_outside_sources_dim() {
    let dim = |text: &str| format!("{}", text.with(crossterm::style::Color::DarkGrey));
    if std::env::var_os(crate::env::NO_COLOR).is_some_and(|v| !v.is_empty()) {
        return;
    }
    let synth_line = line(&entry("synth", "INFO"), 12, &TimeZone::UTC);
    assert!(
        synth_line.contains(" output.audio underrun"),
        "{synth_line:?}"
    );
    let pipewire = line(&entry("pipewire", "ERROR"), 8, &TimeZone::UTC);
    assert!(pipewire.contains(&dim(" pipewire")), "{pipewire:?}");
    let red = format!("{}", "ERROR".with(crossterm::style::Color::Red));
    assert!(
        pipewire.contains(&red),
        "a syslog error is red: {pipewire:?}"
    );
}

#[test]
fn a_synth_line_from_before_targets_shows_synth() {
    let mut old = entry("synth", "INFO");
    old.target = None;
    let shown = plain(&line(&old, 5, &TimeZone::UTC));
    assert_eq!(
        shown,
        "19:20:55.715123  INFO synth underrun CODE_FUNC=get_avail"
    );
}

#[test]
fn json_has_the_target_on_synth_lines_only() {
    let json = serde_json::to_value(underrun()).unwrap();
    assert_eq!(json["source"], "synth");
    assert_eq!(json["target"], "output.audio");
    let kernel = serde_json::to_value(entry("kernel", "ERROR")).unwrap();
    assert!(kernel.get("target").is_none(), "{kernel}");
}
