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
    stream_error(
        &stats,
        &mut tx,
        &cpal::Error::new(cpal::ErrorKind::Xrun),
        Fault::OutputAudio,
    );
    faults.drain();
    assert_eq!(
        faults.last(),
        Some(Fault::OutputAudio(StreamKind::Underrun))
    );
    assert_eq!(stats.snapshot().errors, 1);
}

#[test]
fn an_input_audio_error_is_counted_as_its_own() {
    let stats = Stats::default();
    let mut faults = Faults::new(64);
    let mut tx = faults.ring();
    let error = cpal::Error::new(cpal::ErrorKind::DeviceNotAvailable);
    stream_error(&stats, &mut tx, &error, Fault::InputAudio);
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
