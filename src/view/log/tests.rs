use super::{line, local, padded, toml, Pretty, COLUMN};
use crate::log::read::{dawesome, Entry};
use crossterm::style::Stylize;
use jiff::tz::{Offset, TimeZone};

/// One line of `log.jsonl`, as the JSON layer writes it.
const UNDERRUN: &str = r#"{"timestamp":"2026-12-15T23:38:07.715000Z","level":"WARN","fields":{"message":"underrun","frames":512,"device":"hw:0"},"target":"output.audio"}"#;

fn underrun() -> Entry {
    dawesome(UNDERRUN).unwrap()
}

fn pane() -> Pretty<'static> {
    Pretty {
        time: Some("10:00:00.000"),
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
        format!(
            "10:00:00.000  WARN {} frames=512 device=hw:0",
            padded("underrun")
        )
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
    assert_eq!(event["source"].as_str(), Some("dawesome"));
    assert_eq!(event["target"].as_str(), Some("output.audio"));
    assert_eq!(event["fields"]["frames"].as_integer(), Some(512));
}

/// An entry from `source`; dawesome's carry the target `output.audio`.
fn entry(source: &str, level: &str) -> Entry {
    let mut fields = serde_json::Map::new();
    fields.insert("CODE_FUNC".to_string(), "get_avail".into());
    Entry {
        // 2026-12-15T19:20:55.715123Z
        time: 1_797_362_455_715_123,
        level: level.to_string(),
        source: source.to_string(),
        target: (source == "dawesome").then(|| "output.audio".to_string()),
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
    let time = entry("dawesome", "INFO").time;
    assert_eq!(local(time, &TimeZone::UTC), "19:20:55.715123");
    let pacific = TimeZone::fixed(Offset::constant(-8));
    assert_eq!(local(time, &pacific), "11:20:55.715123");
}

#[test]
fn a_short_text_is_padded_to_the_column_and_a_long_one_kept_whole() {
    assert_eq!(padded("audio"), format!("audio{}", " ".repeat(COLUMN - 5)));
    let long = "x".repeat(COLUMN + 4);
    assert_eq!(padded(&long), long);
}

#[test]
fn a_message_is_padded_only_when_fields_follow_it() {
    let dawesome_line = plain(&line(&entry("dawesome", "INFO"), &TimeZone::UTC));
    let kernel_line = plain(&line(&entry("kernel", "ERROR"), &TimeZone::UTC));
    let start = "19:20:55.715123  INFO".len();
    let fields = start + 1 + 2 * (COLUMN + 1);
    assert_eq!(
        dawesome_line[start..].find("CODE_FUNC="),
        Some(fields - start)
    );
    assert!(!kernel_line.ends_with(' '), "outside fields are JSON's");
}

#[test]
fn dawesome_targets_are_uncoloured_and_outside_sources_dim() {
    let dim = |text: &str| format!("{}", text.with(crossterm::style::Color::DarkGrey));
    if std::env::var_os(crate::env::NO_COLOR).is_some_and(|v| !v.is_empty()) {
        return;
    }
    let dawesome_line = line(&entry("dawesome", "INFO"), &TimeZone::UTC);
    assert!(
        dawesome_line.contains(&format!(" {} underrun", padded("output.audio"))),
        "{dawesome_line:?}"
    );
    let pipewire = line(&entry("pipewire", "ERROR"), &TimeZone::UTC);
    let column = format!(" {}", padded("pipewire"));
    assert!(pipewire.contains(&dim(&column)), "{pipewire:?}");
    let red = format!("{}", "ERROR".with(crossterm::style::Color::Red));
    assert!(
        pipewire.contains(&red),
        "a syslog error is red: {pipewire:?}"
    );
}

#[test]
fn a_dawesome_line_from_before_targets_shows_dawesome() {
    let mut old = entry("dawesome", "INFO");
    old.target = None;
    let shown = plain(&line(&old, &TimeZone::UTC));
    let (source, message) = (padded("dawesome"), padded("underrun"));
    assert_eq!(
        shown,
        format!("19:20:55.715123  INFO {source} {message} CODE_FUNC=get_avail")
    );
}

#[test]
fn json_has_the_target_on_dawesome_lines_only() {
    let json = serde_json::to_value(underrun()).unwrap();
    assert_eq!(json["source"], "dawesome");
    assert_eq!(json["target"], "output.audio");
    let kernel = serde_json::to_value(entry("kernel", "ERROR")).unwrap();
    assert!(kernel.get("target").is_none(), "{kernel}");
}
