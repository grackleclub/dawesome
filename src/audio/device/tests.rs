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
    let snap = stats.snapshot();
    assert_eq!((snap.errors, snap.input_audio_errors), (3, 1));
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
    let snap = stats.snapshot();
    assert_eq!((snap.errors, snap.input_audio_errors), (0, 1));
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
fn a_sample_format_maps_to_its_sample_type() {
    assert_eq!(SampleType::from(SampleFormat::F32), SampleType::F32);
    assert_eq!(SampleType::from(SampleFormat::I16), SampleType::I16);
    assert_eq!(SampleType::from(SampleFormat::U16), SampleType::U16);
    assert_eq!(SampleType::from(SampleFormat::F64), SampleType::Other);
    assert_eq!(SampleType::from(SampleFormat::I24), SampleType::Other);
}

// play reads its snapshots each window, so its run's diagnostics merge them
#[test]
fn merged_snapshots_keep_the_runs_worst_gauges_and_latest_counts() {
    let mut run = Snapshot {
        overruns: 1,
        load: 0.7,
        input_load: 0.2,
        peak: 0.9,
        callback_us_max: 300,
        margin_us_min: Some(500),
        ..Default::default()
    };
    run.merge(&Snapshot {
        overruns: 3,
        load: 0.1,
        input_load: 0.6,
        peak: 0.5,
        callback_us_max: 100,
        margin_us_min: Some(200),
        ..Default::default()
    });
    assert_eq!(
        (run.overruns, run.load, run.input_load, run.peak),
        (3, 0.7, 0.6, 0.9)
    );
    assert_eq!((run.callback_us_max, run.margin_us_min), (300, Some(200)));
    run.merge(&Snapshot::default());
    assert_eq!(run.margin_us_min, Some(200));
}

#[test]
fn each_stream_keeps_its_own_realtime_record() {
    let stats = Stats::default();
    stats.record_load(0.9);
    stats
        .promotion(StreamName::InputAudio)
        .record(Realtime::Promoted);
    stats.promotion(StreamName::InputAudio).record_demotion();
    assert!(stats.promotion(StreamName::OutputAudio).take_heavy());
    assert!(!stats.promotion(StreamName::InputAudio).take_heavy());
    let snap = stats.snapshot();
    assert_eq!((snap.realtime, snap.demotions), (Realtime::Unasked, 0));
    assert_eq!(
        (snap.input_realtime, snap.input_demotions),
        (Realtime::Promoted, 1)
    );
}
