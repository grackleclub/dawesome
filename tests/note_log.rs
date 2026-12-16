// This test has a file to itself so it runs as its own program: tracing
// remembers per program whether anyone listens to each log line, and
// another test's logging setup could make it skip the events checked here.
use std::sync::Arc;

use synth::spec::{Event, Severity};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::{EnvFilter, Layer};

/// One pane event: its target, level, and fields.
type Shown = (String, Severity, Vec<(String, String)>);

/// The target, level, and fields the TUI's pane gets of one MIDI note on
/// and one keyboard note off under `shown`, the filter `tui` gives it.
fn pane(shown: &str) -> Vec<Shown> {
    let (layer, mut queue) = synth::log::queue::queue(4);
    let subscriber = tracing_subscriber::registry().with(layer.with_filter(EnvFilter::new(shown)));
    let labels: [Arc<str>; 1] = [Arc::from("lead")];
    tracing::subscriber::with_default(subscriber, || {
        let on = Event::NoteOn {
            instrument: 0,
            note: 60,
            velocity: 90,
        };
        let off = Event::NoteOff {
            instrument: 0,
            note: 60,
        };
        let keystep = synth::input::Source::Midi(Arc::from("KeyStep"));
        synth::input::note(&on, &labels, &keystep);
        synth::input::note(&off, &labels, &synth::input::Source::Keyboard);
    });
    queue
        .drain()
        .map(|event| (event.target, event.severity, event.fields))
        .collect()
}

fn fields(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

#[test]
fn notes_reach_the_pane_with_verbose_only() {
    assert_eq!(pane("info,script=off"), []);
    assert_eq!(
        pane("debug,script=off"),
        [
            (
                "input.midi".to_string(),
                Severity::Debug,
                fields(&[
                    ("device", "KeyStep"),
                    ("note", "60"),
                    ("velocity", "90"),
                    ("instrument", "lead"),
                ]),
            ),
            (
                "input.keyboard".to_string(),
                Severity::Debug,
                fields(&[("note", "60"), ("instrument", "lead")]),
            ),
        ]
    );
}
