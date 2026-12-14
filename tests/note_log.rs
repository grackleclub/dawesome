// This test has a file to itself so it runs as its own program: tracing
// remembers per program whether anyone listens to each log line, and
// another test's logging setup could make it skip the events checked here.
use synth::spec::{Event, Severity};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::{EnvFilter, Layer};

/// What the TUI's pane gets of one note on and off under `shown`, the
/// filter `tui` gives it.
fn pane(shown: &str) -> Vec<(Severity, String)> {
    let (layer, mut queue) = synth::log::queue::queue(4);
    let subscriber = tracing_subscriber::registry().with(layer.with_filter(EnvFilter::new(shown)));
    let labels = ["lead".to_string()];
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
        synth::input::note(&on, &labels, "midi KeyStep");
        synth::input::note(&off, &labels, "keyboard");
    });
    queue
        .drain()
        .map(|event| {
            let fields = event
                .fields
                .iter()
                .map(|(key, value)| format!(" {key}={value}"));
            (event.severity, event.message + &fields.collect::<String>())
        })
        .collect()
}

#[test]
fn notes_reach_the_pane_with_verbose_only() {
    assert_eq!(pane("info,synth::scene=off,synth::cli=off"), []);
    assert_eq!(
        pane("debug,synth::scene=off,synth::cli=off"),
        [
            (
                Severity::Debug,
                "note on note=60 velocity=90 instrument=lead from=midi KeyStep".to_string()
            ),
            (
                Severity::Debug,
                "note off note=60 instrument=lead from=keyboard".to_string()
            ),
        ]
    );
}
