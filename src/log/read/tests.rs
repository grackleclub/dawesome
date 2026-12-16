use super::*;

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
fn a_synth_line_keeps_its_level_message_and_fields() {
    let line = r#"{"timestamp":"2026-12-15T23:38:07.715000Z","level":"WARN","fields":{"message":"underrun","frames":512},"target":"output.audio"}"#;
    let got = synth(line).unwrap();
    assert_eq!(timestamp(got.time), "2026-12-15T23:38:07.715000Z");
    assert_eq!((got.level.as_str(), got.source.as_str()), ("WARN", "synth"));
    assert_eq!(got.message, "underrun");
    assert_eq!(got.target.as_deref(), Some("output.audio"));
    assert_eq!(got.fields["frames"], 512);
    assert!(!got.fields.contains_key("message"));
    assert_eq!(synth("plain text"), None);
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
            entry(3, "synth", "c"),
            entry(1, "synth", "a"),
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
    let all: Vec<Entry> = (1..=5).map(|t| entry(t, "synth", &t.to_string())).collect();
    assert_eq!(
        messages(&merge(all.clone(), Some(2), Some(4))),
        ["2", "3", "4"]
    );
    assert_eq!(messages(&merge(all.clone(), Some(4), None)), ["4", "5"]);
    assert_eq!(messages(&merge(all, None, Some(1))), ["1"]);
}

fn scratch(test: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("synth-read-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("log.jsonl")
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
    let file = scratch("bounds");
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
    std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
}

#[test]
fn a_missing_tool_is_named_with_what_it_leaves_out() {
    let os = Os {
        name: "pipewire",
        program: "synth-no-such-tool",
        args: Vec::new(),
        parse: journal,
    };
    let (tx, _rx) = mpsc::channel();
    let Err(error) = start(&os, tx) else {
        panic!("a missing program starts");
    };
    let logged = crate::view::log::tests::logged(|| left_out(&os, &error));
    let event: Value = serde_json::from_str(&logged[0]).unwrap();
    assert_eq!(event["target"], "log");
    assert_eq!(event["fields"]["message"], "left out");
    assert_eq!(event["fields"]["source"], "pipewire");
    assert_eq!(event["fields"]["program"], "synth-no-such-tool");
    assert_eq!(event["fields"]["error"], "not found");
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
fn a_span_close_reads_as_its_path_and_times() {
    // the innermost span closes first
    let close = crate::view::log::tests::logged(|| {
        let path = "scenes/lick.lua";
        let _load = tracing::debug_span!(target: "synth::script::bake", "load", ?path).entered();
        let _instrument =
            tracing::debug_span!(target: "synth::script::bake", "bake_instrument", sample_rate = 48000)
                .entered();
        let _wave =
            tracing::debug_span!(target: "synth::script::bake", "bake_wave", points = 2048).entered();
    })
    .remove(0);
    let got = synth(&close).unwrap();
    assert_eq!(got.message, "load > bake_instrument > bake_wave");
    assert!(got.fields.contains_key("busy"), "{:?}", got.fields);
    assert!(got.fields.contains_key("idle"), "{:?}", got.fields);
}
