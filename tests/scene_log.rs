// This test has a file to itself so it runs as its own program: tracing
// remembers per program whether anyone listens to each log line, and
// another test's logging setup could make it skip the events checked here.
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl Write for Captured {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// `print` and each `synth.log` level reach the log as an event with its
/// line and fields, and as a diagnostic.
#[test]
fn print_and_every_log_level_reach_the_log() {
    let captured = Captured::default();
    let writer = captured.clone();
    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_max_level(tracing::Level::DEBUG)
        .with_writer(move || writer.clone())
        .finish();
    let path = Path::new("tests/lua/cases/print_and_every_log_level_reach_the_log.lua");
    let scene = tracing::subscriber::with_default(subscriber, || {
        synth::script::load(path, 48000, None, usize::MAX).unwrap()
    });
    let at = |line: u32| format!("{}:{line}", path.display());

    let captured = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
    let events: Vec<String> = captured
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .filter(|event| event["target"] == "synth::scene")
        .map(|event| {
            let fields = &event["fields"];
            format!(
                "{} {} {} {}",
                event["level"].as_str().unwrap(),
                fields["at"].as_str().unwrap(),
                fields["message"].as_str().unwrap(),
                fields["fields"].as_str().unwrap_or("-"),
            )
        })
        .collect();
    assert_eq!(
        events,
        [
            format!("INFO {} custom\tnil\ttrue -", at(6)),
            format!(
                r#"DEBUG {} table {{"size":2048,"wave":"function (stock)/waves/sine.lua:3"}}"#,
                at(7)
            ),
            format!(r#"INFO {} cutoff {{"hz":800}}"#, at(8)),
            format!("WARN {} bright -", at(9)),
            format!(
                r#"ERROR {} no tuning for this key {{"key":61,"name":"C#"}}"#,
                at(10)
            ),
        ]
    );

    let logged: Vec<String> = scene
        .logged
        .iter()
        .map(|d| {
            format!(
                "{} {} {}",
                d.severity().label(),
                d.at.as_deref().unwrap(),
                d.text()
            )
        })
        .collect();
    assert_eq!(
        logged,
        [
            format!("INFO {} custom\tnil\ttrue", at(6)),
            format!(
                r#"DEBUG {} table size=2048 wave="function (stock)/waves/sine.lua:3""#,
                at(7)
            ),
            format!("INFO {} cutoff hz=800", at(8)),
            format!("WARN {} bright", at(9)),
            format!(
                r#"ERROR {} no tuning for this key key=61 name="C#""#,
                at(10)
            ),
        ]
    );
    let fields = &scene.logged[4].fields;
    assert_eq!(
        *fields,
        [
            ("key".to_string(), serde_json::json!(61)),
            ("name".to_string(), serde_json::json!("C#")),
        ]
    );
    assert!(!scene.clean());
}
