use super::*;
use crate::script::tests::TempDir;

const JOURNAL: &str = include_str!("journal.jsonl");
const KERNEL: &str = include_str!("kernel.jsonl");
const COREAUDIO: &str = include_str!("coreaudio.ndjson");

fn entry(time: i64, source: &str, message: &str) -> Entry {
    Entry {
        time,
        level: "INFO".to_string(),
        source: source.to_string(),
        target: None,
        message: message.to_string(),
        fields: Map::new(),
    }
}

fn messages(entries: &[Entry]) -> Vec<&str> {
    entries.iter().map(|e| e.message.as_str()).collect()
}

#[test]
fn a_dawesome_line_keeps_its_level_target_message_and_fields() {
    let line = r#"{"timestamp":"2026-12-15T23:38:07.715000Z","level":"WARN","fields":{"message":"underrun","frames":512},"target":"output.audio"}"#;
    let mut fields = Map::new();
    fields.insert("frames".to_string(), 512.into());
    assert_eq!(
        dawesome(line),
        Some(Entry {
            time: parse_time("2026-12-15T23:38:07.715000Z").unwrap(),
            level: "WARN".to_string(),
            source: DAWESOME.to_string(),
            target: Some("output.audio".to_string()),
            message: "underrun".to_string(),
            fields,
        })
    );
    assert_eq!(dawesome("plain text"), None);
}

#[test]
fn a_journal_line_is_tagged_with_its_unit() {
    let got: Vec<Entry> = JOURNAL.lines().filter_map(journal).collect();
    assert_eq!(got.len(), 2);
    // when pipewire logged it, not when journald received it
    assert_eq!(got[0].time, 1_797_377_887_715_056);
    assert_eq!(timestamp(got[0].time), "2026-12-15T23:38:07.715056Z");
    assert_eq!(got[0].fields["CODE_FUNC"], "get_avail");
    assert!(!got[0].fields.contains_key("MESSAGE"));
    assert_eq!(
        (got[0].level.as_str(), got[0].source.as_str()),
        ("WARN", "pipewire")
    );
    assert!(got[0].message.contains("snd_pcm_avail after recover"));
    // a message that is not UTF-8 comes as bytes
    assert_eq!(
        (got[1].level.as_str(), got[1].source.as_str()),
        ("ERROR", "wireplumber")
    );
    assert_eq!(got[1].message, "spa.alsa\u{fffd}");
}

#[test]
fn only_the_kernels_sound_lines_are_kept() {
    let got: Vec<Entry> = KERNEL.lines().filter_map(kernel).collect();
    assert_eq!(got.len(), 1);
    assert_eq!(
        (got[0].level.as_str(), got[0].source.as_str()),
        ("ERROR", "kernel")
    );
    assert!(got[0].message.starts_with("snd_hda_intel"));
}

#[test]
fn a_coreaudio_line_is_read_in_its_offset() {
    let got: Vec<Entry> = COREAUDIO.lines().filter_map(coreaudio).collect();
    assert_eq!(got.len(), 2, "the filter line is not an event");
    assert_eq!(timestamp(got[0].time), "2026-12-15T18:23:45.123456Z");
    assert_eq!(
        (got[0].level.as_str(), got[0].source.as_str()),
        ("ERROR", "coreaudio")
    );
    assert!(got[0].message.contains("skipping cycle due to overload"));
    assert_eq!(got[1].level, "INFO");
    assert_eq!(got[0].fields["processID"], 321);
    assert!(!got[0].fields.contains_key("eventMessage"));
}

#[test]
fn journal_lines_sort_by_when_they_were_logged() {
    let line = |logged: Option<&str>, received: &str, message: &str| {
        let logged = logged.map_or(String::new(), |t| {
            format!(r#""_SOURCE_REALTIME_TIMESTAMP":"{t}","#)
        });
        format!(
            r#"{{{logged}"__REALTIME_TIMESTAMP":"{received}","PRIORITY":"6","_SYSTEMD_USER_UNIT":"pipewire.service","MESSAGE":"{message}"}}"#
        )
    };
    // journald received the first one last
    let lines = [
        line(Some("100"), "400", "first"),
        line(Some("200"), "300", "second"),
        line(None, "250", "third"),
    ];
    let got: Vec<Entry> = lines.iter().filter_map(|l| journal(l)).collect();
    assert_eq!(
        messages(&merge(got, None, None)),
        ["first", "second", "third"]
    );
}

#[test]
fn levels_map_to_tracing_names() {
    let syslog: Vec<&str> = (0..=7).map(syslog_level).collect();
    assert_eq!(
        syslog,
        ["ERROR", "ERROR", "ERROR", "ERROR", "WARN", "INFO", "INFO", "DEBUG"]
    );
    let macos = ["Fault", "Error", "Default", "Info", "Debug"].map(message_type_level);
    assert_eq!(macos, ["ERROR", "ERROR", "INFO", "INFO", "DEBUG"]);
}

#[test]
fn entries_merge_by_time_keeping_order_at_a_tie() {
    let merged = merge(
        vec![
            entry(3, "dawesome", "c"),
            entry(1, "dawesome", "a"),
            entry(2, "pipewire", "b"),
            entry(3, "kernel", "d"),
        ],
        None,
        None,
    );
    assert_eq!(messages(&merged), ["a", "b", "c", "d"]);
}

#[test]
fn since_and_until_bound_the_merge_inclusively() {
    let all: Vec<Entry> = (1..=5)
        .map(|t| entry(t, "dawesome", &t.to_string()))
        .collect();
    assert_eq!(
        messages(&merge(all.clone(), Some(2), Some(4))),
        ["2", "3", "4"]
    );
    assert_eq!(messages(&merge(all.clone(), Some(4), None)), ["4", "5"]);
    assert_eq!(messages(&merge(all, None, Some(1))), ["1"]);
}

/// A log file path in a fresh folder, removed when the folder drops.
fn scratch(test: &str) -> (TempDir, std::path::PathBuf) {
    let dir = TempDir::new(&format!("read-{test}"));
    let path = dir.join("log.jsonl");
    (dir, path)
}

fn event(time: &str, message: &str) -> String {
    format!(r#"{{"timestamp":"{time}","level":"INFO","fields":{{"message":"{message}"}}}}"#)
}

const NONE: Skip = Skip {
    pipewire: true,
    wireplumber: true,
    kernel: true,
    coreaudio: true,
};

fn read_all(file: &Path, options: &Options) -> Vec<String> {
    let mut got = Vec::new();
    read(file, options, |entry| {
        got.push(entry.message.clone());
        Ok(())
    })
    .unwrap();
    got
}

#[test]
fn the_reader_bounds_the_log_by_since_and_until() {
    let (_dir, file) = scratch("bounds");
    let lines = [
        event("2026-12-15T10:00:00Z", "one"),
        event("2026-12-15T10:00:02Z", "three"),
        event("2026-12-15T10:00:01Z", "two"),
    ];
    std::fs::write(&file, lines.join("\n") + "\n").unwrap();
    let options = Options {
        skip: NONE,
        ..Options::default()
    };
    assert_eq!(read_all(&file, &options), ["one", "two", "three"]);
    let bounded = Options {
        since: parse_time("2026-12-15T10:00:01Z"),
        until: parse_time("2026-12-15T10:00:01Z"),
        ..options
    };
    assert_eq!(read_all(&file, &bounded), ["two"]);
}

#[test]
fn a_missing_tool_is_not_found() {
    let os = Os {
        name: "pipewire",
        program: "dawesome-no-such-tool",
        args: Vec::new(),
        parse: journal,
    };
    let (tx, _rx) = mpsc::channel();
    assert!(matches!(start(&os, tx), Err(Unread::NotFound)));
}

#[test]
fn times_parse_with_any_offset_and_print_as_utc() {
    let utc = parse_time("2026-12-15T18:23:45.5Z").unwrap();
    assert_eq!(parse_time("2026-12-15 10:23:45.500000-0800"), Some(utc));
    assert_eq!(parse_time("2026-12-15T19:23:45.5+01:00"), Some(utc));
    assert_eq!(timestamp(utc), "2026-12-15T18:23:45.500000Z");
    assert_eq!(parse_time("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(timestamp(-1), "1969-12-31T23:59:59.999999Z");
    for bad in [
        "2026-12-15T18:23:45",
        "2026-13-15T18:23:45Z",
        "yesterday",
        "2026-12-15T18:23:45.Z",
    ] {
        assert_eq!(parse_time(bad), None, "{bad}");
    }
}

#[test]
fn bounds_are_rfc_3339_or_a_duration_ago() {
    let now = parse_time("2026-12-16T12:00:00Z").unwrap();
    let hour = 3_600_000_000;
    assert_eq!(bound("3h", now), Some(now - 3 * hour));
    assert_eq!(bound("90m", now), Some(now - 3 * hour / 2));
    assert_eq!(bound("1h30m", now), Some(now - 3 * hour / 2));
    assert_eq!(bound("3d", now), Some(now - 72 * hour));
    assert_eq!(bound("2w", now), Some(now - 336 * hour));
    assert_eq!(bound("2026-12-16T09:00:00Z", now), Some(now - 3 * hour));
    assert_eq!(
        bound("2026-12-16T01:00:00-08:00", now),
        Some(now - 3 * hour)
    );
    for bad in ["", "3", "yesterday", "2026-12-16T09:00:00", "1mo"] {
        assert_eq!(bound(bad, now), None, "{bad}");
    }
}

#[test]
fn following_starts_now_unless_since_is_given() {
    assert_eq!(begin(true, None), Begin::Now);
    assert_eq!(begin(true, Some(5)), Begin::At(5));
    assert_eq!(begin(false, None), Begin::First);
    assert_eq!(begin(false, Some(5)), Begin::At(5));
}
