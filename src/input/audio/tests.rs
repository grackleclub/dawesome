use super::*;

fn tee_of(frames: usize, channels: usize) -> (rtrb::Producer<f32>, crate::audio::Tee) {
    crate::audio::tee(frames, channels)
}

#[test]
fn input_audio_frames_reach_the_tee_as_f32() {
    let (mut tx, mut tee) = tee_of(4, 2);
    let data = [i16::MAX, i16::MIN, 0, 0];
    let taken = take(&data, 2, Channel::All, &mut tx);
    assert_eq!(taken.dropped, 0);
    let read: Vec<f32> = std::iter::from_fn(|| tee.samples.pop().ok()).collect();
    let want: Vec<f32> = data.iter().map(|&s| f32::from_sample(s)).collect();
    assert_eq!(read, want);
}

#[test]
fn the_input_audio_peak_reads_the_meters_channel() {
    let (mut tx, _tee) = tee_of(8, 2);
    let data = [0.25f32, -0.75, 0.5, 0.1];
    assert_eq!(take(&data, 2, Channel::One(0), &mut tx).peak, 0.5);
    assert_eq!(take(&data, 2, Channel::One(1), &mut tx).peak, 0.75);
    assert_eq!(take(&data, 2, Channel::All, &mut tx).peak, 0.75);
}

#[test]
fn a_non_finite_input_audio_sample_is_left_out_of_the_peak() {
    let (mut tx, _tee) = tee_of(8, 1);
    let data = [0.5f32, f32::INFINITY, f32::NAN];
    assert_eq!(take(&data, 1, Channel::All, &mut tx).peak, 0.5);
}

// three frames into room for two: whole frames only, the rest counted
#[test]
fn a_full_input_audio_tee_keeps_whole_frames_and_counts_the_rest() {
    let (mut tx, tee) = tee_of(2, 2);
    let data = [1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0];
    assert_eq!(take(&data, 2, Channel::All, &mut tx).dropped, 1);
    assert_eq!(tee.samples.slots(), 4);
}

#[test]
fn a_full_input_audio_tee_is_a_fault_and_its_peak_a_gauge() {
    let stats = Stats::default();
    let mut faults = Faults::new(64);
    let mut tx = faults.ring();
    let taken = Taken {
        peak: 0.5,
        dropped: 3,
    };
    account(&stats, &mut tx, &taken);
    faults.drain();
    assert_eq!(
        faults.last(),
        Some(Fault::InputAudioTeeDropped { frames: 3 })
    );
    let snap = stats.snapshot();
    assert_eq!(
        (snap.input_audio_peak, snap.input_audio_tee_dropped),
        (0.5, 3)
    );
    let snap = stats.snapshot();
    assert_eq!(
        (snap.input_audio_peak, snap.input_audio_tee_dropped),
        (0.0, 3)
    );
}

#[test]
fn the_input_audio_callback_never_allocates() {
    let stats = Stats::default();
    let mut faults = Faults::new(64);
    let mut reporter = faults.ring();
    let (mut tx, _tee) = tee_of(4, 2);
    let data = [1i32 << 30; 64];
    let room = reporter.slots();
    let info = allocation_counter::measure(|| {
        for _ in 0..room + 1 {
            let taken = take(&data, 2, Channel::One(1), &mut tx);
            account(&stats, &mut reporter, &taken);
        }
    });
    assert_eq!(info.count_total, 0);
}

#[test]
fn an_input_callback_over_its_budget_is_an_overrun() {
    let stats = Stats::default();
    let mut faults = Faults::new(8);
    let mut tx = faults.ring();
    // 32 frames at 48 kHz is a 666 µs deadline
    timed(&stats, &mut tx, 32, 500, 48_000);
    assert_eq!(stats.snapshot().input_overruns, 0);
    timed(&stats, &mut tx, 32, 900, 48_000);
    faults.drain();
    assert_eq!(
        faults.last(),
        Some(Fault::Overrun {
            stream: StreamName::InputAudio,
            used_us: 900,
            budget_us: 666,
        })
    );
    assert_eq!(stats.snapshot().input_overruns, 1);
    assert_eq!(stats.snapshot().overruns, 0);
}

#[test]
fn an_input_callback_records_its_load() {
    let stats = Stats::default();
    let mut faults = Faults::new(8);
    let mut tx = faults.ring();
    // 32 frames at 48 kHz is a 666 µs deadline
    timed(&stats, &mut tx, 32, 222, 48_000);
    assert!(!stats.promotion(StreamName::InputAudio).take_heavy());
    let load = stats.snapshot().input_load;
    assert!((load - 222.0 / 666.666).abs() < 1e-3, "{load}");
    timed(&stats, &mut tx, 32, 400, 48_000);
    assert!(stats.promotion(StreamName::InputAudio).take_heavy());
    let snap = stats.snapshot();
    assert!(snap.input_load > 0.5);
    assert_eq!(snap.input_budget_us, 666);
    // a gauge: a snapshot resets it
    assert_eq!(stats.snapshot().input_load, 0.0);
}

#[test]
fn a_step_is_brought_within_the_sizes_the_input_takes() {
    let range = cpal::SupportedBufferSize::Range { min: 64, max: 512 };
    assert_eq!(within(128, &range), 128);
    assert_eq!(within(32, &range), 64);
    assert_eq!(within(1024, &range), 512);
    assert_eq!(within(96, &cpal::SupportedBufferSize::Unknown), 96);
}
