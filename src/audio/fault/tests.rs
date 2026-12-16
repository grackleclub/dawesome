use super::*;
use std::time::Duration;

#[test]
fn each_fault_reads_as_text() {
    let cases = [
        (
            Fault::OutputAudio(StreamKind::Underrun),
            "output.audio: underrun",
        ),
        (
            Fault::Overrun {
                stream: StreamName::OutputAudio,
                used_us: 1200,
                budget_us: 1000,
            },
            "output.audio overrun 1200 of 1000 µs",
        ),
        (Fault::Dropped, "event dropped, queue full"),
        (
            Fault::OutputAudioTeeDropped { frames: 3 },
            "output.audio tee dropped 3 frames",
        ),
        (
            Fault::InputAudio(StreamKind::DeviceGone),
            "input.audio: device gone",
        ),
        (
            Fault::InputAudioTeeDropped { frames: 2 },
            "input.audio tee dropped 2 frames",
        ),
        (
            Fault::InputKeyboard(io::ErrorKind::UnexpectedEof),
            "input.keyboard: unexpected end of file",
        ),
    ];
    for (fault, text) in cases {
        assert_eq!(fault.to_string(), text);
    }
}

fn at(base: Instant, ms: u64, fault: Fault) -> Stamped {
    Stamped {
        at: base + Duration::from_millis(ms),
        fault,
    }
}

// the later ring is drained first, so only the stamps can put the
// underrun last
#[test]
fn drain_orders_every_ring_by_time() {
    let base = Instant::now();
    let mut faults = Faults::new(4);
    let mut audio = faults.ring();
    let mut input = faults.ring();
    let underrun = Fault::OutputAudio(StreamKind::Underrun);
    input.0.push(at(base, 1, Fault::Dropped)).unwrap();
    audio.0.push(at(base, 2, underrun)).unwrap();
    faults.drain();
    assert_eq!(faults.last(), Some(underrun));
    assert!(faults.rings.iter().all(rtrb::Consumer::is_empty));
}

#[test]
fn equal_stamps_keep_drain_order() {
    let base = Instant::now();
    let mut faults = Faults::new(4);
    let mut audio = faults.ring();
    let mut input = faults.ring();
    audio.0.push(at(base, 1, Fault::Dropped)).unwrap();
    input
        .0
        .push(at(base, 1, Fault::OutputAudio(StreamKind::Underrun)))
        .unwrap();
    faults.drain();
    assert_eq!(
        faults.last(),
        Some(Fault::OutputAudio(StreamKind::Underrun))
    );
}

#[test]
fn a_fault_stamped_earlier_does_not_replace_the_last() {
    let base = Instant::now();
    let mut faults = Faults::new(4);
    let mut audio = faults.ring();
    let mut input = faults.ring();
    audio.0.push(at(base, 2, Fault::Dropped)).unwrap();
    faults.drain();
    input
        .0
        .push(at(base, 1, Fault::OutputAudio(StreamKind::Underrun)))
        .unwrap();
    faults.drain();
    assert_eq!(faults.last(), Some(Fault::Dropped));
}

#[test]
fn a_fault_is_plain_data() {
    fn copy<T: Copy + Send>() {}
    copy::<Fault>();
    copy::<Stamped>();
}

/// What draining `faults` logs.
fn logged(faults: &[Fault]) -> Vec<crate::log::queue::Event> {
    use tracing_subscriber::layer::SubscriberExt;
    let (layer, mut events) = crate::log::queue::queue(16);
    let mut drained = Faults::new(16);
    drained.device = "pads".to_string();
    let mut tx = drained.ring();
    for &fault in faults {
        tx.push(fault);
    }
    let subscriber = tracing_subscriber::registry().with(layer);
    tracing::subscriber::with_default(subscriber, || drained.drain());
    events.drain().collect()
}

#[test]
fn an_underrun_is_an_error_with_what_synth_knew() {
    let events = logged(&[Fault::Underrun {
        stream: StreamName::OutputAudio,
        buffer: 64,
        streak: 3,
        last_callback_us: 3126,
    }]);
    assert_eq!(events.len(), 1);
    let event = &events[0];
    assert_eq!(event.severity, crate::spec::Severity::Error);
    assert_eq!(event.target, "output.audio");
    assert_eq!(event.message, "underrun");
    let field = |key: &str| {
        event
            .fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.trim_matches('"').to_string())
    };
    assert_eq!(field("device").as_deref(), Some("pads"));
    assert_eq!(field("stream"), None, "the target names it");
    assert_eq!(field("buffer").as_deref(), Some("64"));
    assert_eq!(field("streak").as_deref(), Some("3"));
    assert_eq!(field("last_callback_ms").as_deref(), Some("3.126"));
}

#[test]
fn each_fault_logs_at_its_level() {
    use crate::spec::Severity::{Error, Warn};
    let cases = [
        (Fault::Dropped, Error, "output.audio"),
        (
            Fault::InputAudioTeeDropped { frames: 2 },
            Error,
            "input.audio",
        ),
        (
            Fault::OutputAudioTeeDropped { frames: 3 },
            Warn,
            "output.audio",
        ),
        (Fault::TimingDropped { records: 4 }, Warn, "output.audio"),
        (
            Fault::Overrun {
                stream: StreamName::InputAudio,
                used_us: 900,
                budget_us: 666,
            },
            Warn,
            "input.audio",
        ),
        (
            Fault::OutputAudio(StreamKind::DeviceGone),
            Warn,
            "output.audio",
        ),
        (
            Fault::InputKeyboard(std::io::ErrorKind::BrokenPipe),
            Warn,
            "input.keyboard",
        ),
    ];
    for (fault, severity, target) in cases {
        let events = logged(&[fault]);
        assert_eq!(events.len(), 1, "{fault:?}");
        assert_eq!(events[0].severity, severity, "{fault:?}");
        assert_eq!(events[0].target, target, "{fault:?}");
    }
}

#[test]
fn timing_dropped_names_its_count() {
    let events = logged(&[Fault::TimingDropped { records: 4 }]);
    assert_eq!(events[0].message, "timing dropped");
    assert!(events[0]
        .fields
        .iter()
        .any(|(key, value)| key == "records" && value == "4"));
}
