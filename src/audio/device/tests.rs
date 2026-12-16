use super::*;
use crate::audio::Faults;

// a count, not a gauge: taking a snapshot must not reset it
#[test]
fn dropped_events_accumulate_across_snapshots() {
    let stats = Stats::default();
    stats.record_dropped();
    stats.record_dropped();
    assert_eq!(stats.snapshot().dropped, 2);
    assert_eq!(stats.snapshot().dropped, 2);
}

#[test]
fn a_stream_error_keeps_its_kind() {
    let stats = Stats::default();
    let mut faults = Faults::new(64);
    let mut tx = faults.ring();
    let error = cpal::Error::new(cpal::ErrorKind::DeviceChanged);
    stream_error(&stats, &mut tx, &error, StreamName::OutputAudio);
    faults.drain();
    assert_eq!(
        faults.last(),
        Some(Fault::OutputAudio(StreamKind::DeviceChanged))
    );
    assert_eq!(stats.snapshot().errors, 1);
}

#[test]
fn an_underrun_carries_its_streams_counters() {
    let stats = Stats::default();
    stats.buffer_frames.store(64, Ordering::Relaxed);
    stats.callback_us.store(3126, Ordering::Relaxed);
    stats.input_buffer_frames.store(128, Ordering::Relaxed);
    stats.input_callback_us.store(40, Ordering::Relaxed);
    let mut faults = Faults::new(64);
    let mut tx = faults.ring();
    let xrun = cpal::Error::new(cpal::ErrorKind::Xrun);
    for _ in 0..3 {
        stream_error(&stats, &mut tx, &xrun, StreamName::OutputAudio);
    }
    faults.drain();
    assert_eq!(
        faults.last(),
        Some(Fault::Underrun {
            stream: StreamName::OutputAudio,
            buffer: 64,
            streak: 3,
            last_callback_us: 3126,
        })
    );
    stream_error(&stats, &mut tx, &xrun, StreamName::InputAudio);
    faults.drain();
    assert_eq!(
        faults.last(),
        Some(Fault::Underrun {
            stream: StreamName::InputAudio,
            buffer: 128,
            streak: 1,
            last_callback_us: 40,
        })
    );
    assert_eq!(stats.snapshot().errors, 4);
}

#[test]
fn an_input_audio_error_is_counted_as_its_own() {
    let stats = Stats::default();
    let mut faults = Faults::new(64);
    let mut tx = faults.ring();
    let error = cpal::Error::new(cpal::ErrorKind::DeviceNotAvailable);
    stream_error(&stats, &mut tx, &error, StreamName::InputAudio);
    faults.drain();
    assert_eq!(
        faults.last(),
        Some(Fault::InputAudio(StreamKind::DeviceGone))
    );
    assert_eq!(stats.snapshot().errors, 1);
}

const RANGE: cpal::SupportedBufferSize = cpal::SupportedBufferSize::Range { min: 64, max: 4096 };

#[test]
fn no_setting_leaves_the_buffer_to_the_platform() {
    assert_eq!(
        buffer_size(None, &RANGE).unwrap(),
        cpal::BufferSize::Default
    );
}

#[test]
fn a_size_in_range_is_asked_for() {
    assert_eq!(
        buffer_size(Some(128), &RANGE).unwrap(),
        cpal::BufferSize::Fixed(128)
    );
}

#[test]
fn a_size_outside_the_device_range_is_named() {
    let error = buffer_size(Some(32), &RANGE).unwrap_err();
    assert!(
        matches!(
            error,
            Error::BufferFrames {
                frames: 32,
                min: 64,
                max: 4096
            }
        ),
        "{error}"
    );
}

#[test]
fn a_device_with_no_range_gets_the_request() {
    let unknown = cpal::SupportedBufferSize::Unknown;
    assert_eq!(
        buffer_size(Some(32), &unknown).unwrap(),
        cpal::BufferSize::Fixed(32)
    );
}

#[test]
fn an_open_logs_at_its_stream_with_its_settings() {
    use crate::log::Log;
    let event = Event::Opened {
        stream: StreamName::InputAudio,
        device: "pads".to_string(),
        sample_rate: 48_000,
        channels: 2,
        format: SampleFormat::F32,
        buffer: 128,
    };
    let traced = crate::log::traced(|| event.log());
    assert_eq!(traced[0].target, "input.audio");
    assert_eq!(traced[0].severity, crate::spec::Severity::Info);
    let got: Vec<_> = ["device", "sample_rate", "channels", "format", "buffer"]
        .iter()
        .map(|key| traced[0].field(key))
        .collect();
    assert_eq!(
        got,
        [
            Some("pads"),
            Some("48000"),
            Some("2"),
            Some("F32"),
            Some("128")
        ]
    );
}
