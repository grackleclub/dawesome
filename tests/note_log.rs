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
        let keystep = synth::input::Source::Midi("KeyStep".to_string());
        synth::input::note(&on, &labels, &keystep);
        synth::input::note(&off, &labels, &synth::input::Source::Keyboard);
    });
    queue
        .drain()
        .map(|event| {
            let fields = event
                .fields
                .iter()
                .map(|(key, value)| format!(" {key}={value}"));
            let line = format!("{} {}", event.target, event.message);
            (event.severity, line + &fields.collect::<String>())
        })
        .collect()
}

#[test]
fn notes_reach_the_pane_with_verbose_only() {
    assert_eq!(pane("info,script=off"), []);
    assert_eq!(
        pane("debug,script=off"),
        [
            (
                Severity::Debug,
                "input.midi note on device=KeyStep note=60 velocity=90 instrument=lead".to_string()
            ),
            (
                Severity::Debug,
                "input.keyboard note off note=60 instrument=lead".to_string()
            ),
        ]
    );
}
