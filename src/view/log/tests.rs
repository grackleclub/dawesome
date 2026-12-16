use std::io;
use std::sync::{Arc, Mutex};

use tracing_subscriber::layer::SubscriberExt;

use super::{toml, Pretty};
use crate::log::read::{synth, Entry};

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
        tracing::warn!(target: "synth::audio::fault", frames = 512, device = "hw:0", "underrun");
    });
    synth(&logged[0]).unwrap()
}

fn pane() -> Pretty<'static> {
    Pretty {
        time: "10:00:00.000",
        level: "WARN",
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
    assert_eq!(event["fields"]["frames"].as_integer(), Some(512));
}
