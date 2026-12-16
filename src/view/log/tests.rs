use std::io;
use std::sync::{Arc, Mutex};

use tracing_subscriber::layer::SubscriberExt;

use super::{line, toml, WIDTH};
use crate::log::read::{synth, Entry};

/// Wide enough that no test event wraps.
const WIDE: usize = 200;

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
fn logged(emit: impl FnOnce()) -> Vec<String> {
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

/// `shown` past its `HH:MM:SS.mmm` time, which the clock sets.
fn untimed(shown: &str) -> &str {
    let (time, rest) = shown.split_at(12);
    let shape = time.bytes().enumerate().all(|(at, byte)| match at {
        2 | 5 => byte == b':',
        8 => byte == b'.',
        _ => byte.is_ascii_digit(),
    });
    assert!(shape, "{shown:?}");
    rest
}

#[test]
fn an_event_reads_as_time_level_message_then_fields() {
    assert_eq!(
        untimed(&line(&underrun(), false, WIDE)),
        "  WARN synth underrun frames=512 device=hw:0"
    );
}

#[test]
fn long_fields_go_one_per_line() {
    let narrow = 30;
    assert_eq!(
        untimed(&line(&underrun(), false, narrow)),
        "  WARN synth underrun\n\
         \x20                        frames=512\n\
         \x20                        device=hw:0"
    );
}

#[test]
fn colour_adds_escapes_around_the_same_text() {
    let coloured = line(&underrun(), true, WIDTH);
    if std::env::var_os(crate::env::NO_COLOR).is_none_or(|v| v.is_empty()) {
        assert!(coloured.contains('\x1b'), "{coloured:?}");
    }
    assert!(coloured.contains("underrun"));
}

#[test]
fn a_span_close_reads_as_its_path_and_times() {
    // the innermost span closes first
    let close = logged(|| {
        let path = "scenes/lick.lua";
        let _load = tracing::debug_span!(target: "synth::script::bake", "load", ?path).entered();
        let _instrument =
            tracing::debug_span!(target: "synth::script::bake", "bake_instrument", sample_rate = 48000)
                .entered();
        let _wave =
            tracing::debug_span!(target: "synth::script::bake", "bake_wave", points = 2048).entered();
    })
    .remove(0);
    let shown = line(&synth(&close).unwrap(), false, WIDE);
    let rest = untimed(&shown);
    let path = " DEBUG synth load > bake_instrument > bake_wave busy=";
    assert!(rest.starts_with(path), "{shown:?}");
    assert!(rest.contains(" idle="), "{shown:?}");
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
