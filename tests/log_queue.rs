// This test has a file to itself so it runs as its own program: tracing
// remembers per program whether anyone listens to each log line, and
// another test's logging setup could make it skip the events checked here.
use synth::spec::Severity;
use tracing_subscriber::layer::SubscriberExt;

/// Each event arrives with its level and fields; past the queue's size
/// they are dropped and counted.
#[test]
fn events_queue_then_drop_and_count() {
    let (layer, mut queue) = synth::log::queue::queue(2);
    let subscriber = tracing_subscriber::registry().with(layer);
    tracing::subscriber::with_default(subscriber, || {
        tracing::warn!(device = "pads", "midi device not found");
        tracing::debug!(frames = 512, "input.audio unread");
        tracing::error!("lost");
    });
    let shown: Vec<_> = queue
        .drain()
        .map(|event| (event.severity, event.message, event.fields))
        .collect();
    let field = |key: &str, value: &str| vec![(key.to_string(), value.to_string())];
    assert_eq!(
        shown,
        [
            (
                Severity::Warn,
                "midi device not found".to_string(),
                field("device", "pads")
            ),
            (
                Severity::Debug,
                "input.audio unread".to_string(),
                field("frames", "512")
            ),
        ]
    );
    assert_eq!(queue.dropped(), 1);
}

/// The pane's clock reads as `synth log` reads the same event's.
#[test]
fn an_event_has_the_clock_the_log_file_has() {
    let file = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let writer = {
        let file = std::sync::Arc::clone(&file);
        move || Writer(std::sync::Arc::clone(&file))
    };
    let (layer, mut queue) = synth::log::queue::queue(1);
    let subscriber = tracing_subscriber::registry()
        .with(layer)
        .with(synth::log::layer(writer));
    tracing::subscriber::with_default(subscriber, || tracing::warn!("bright"));
    let pane = queue.drain().next().unwrap().timestamp;
    let file = String::from_utf8(file.lock().unwrap().clone()).unwrap();
    let file: serde_json::Value = serde_json::from_str(file.trim()).unwrap();
    let file = file["timestamp"].as_str().unwrap();
    let ms = |time: &str| -> i64 {
        let (hms, ms) = time.split_once('.').unwrap();
        let hms: Vec<i64> = hms.split(':').map(|n| n.parse().unwrap()).collect();
        ((hms[0] * 60 + hms[1]) * 60 + hms[2]) * 1000 + ms.parse::<i64>().unwrap()
    };
    let (pane, file) = (
        synth::view::log::clock(&pane),
        synth::view::log::clock(file),
    );
    assert_eq!(pane.len(), "03:58:48.805".len(), "{pane}");
    // stamped twice for one event, so a millisecond may tick between
    let apart = (ms(pane) - ms(file)).rem_euclid(86_400_000);
    assert!(apart.min(86_400_000 - apart) < 1000, "{pane} {file}");
}

struct Writer(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Writer {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
