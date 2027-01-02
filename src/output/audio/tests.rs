use super::*;
use crate::audio::Feed;
use crate::spec::{Event, Freqs, Instrument, Segment};

fn player() -> Player {
    let flat = || Segment {
        curve: vec![1.0],
        ms: 0.0,
    };
    let instrument = Instrument::new(
        vec![0.25, -0.5, 1.0, -1.0].into(),
        flat(),
        flat(),
        1.0,
        flat(),
        1,
        std::time::Duration::from_millis(5),
    )
    .unwrap();
    let mut hz = [0.0; 128];
    hz[1] = 1.0;
    let on = Event::NoteOn {
        instrument: 0,
        note: 1,
        velocity: 127,
        root: None,
    };
    // the second ring, as a MIDI device's, so its count is told apart
    let (_, keys) = rtrb::RingBuffer::new(1);
    let (mut midi, midi_rx) = rtrb::RingBuffer::new(1);
    midi.push(on).unwrap();
    Player::new(
        Feed::Live {
            instruments: vec![instrument],
            events: vec![keys, midi_rx],
        },
        Freqs::unchecked(hz),
        4.0,
    )
}

// three channels do not divide SCRATCH, so a pass that split a frame
// would show here as a shifted or repeated sample
#[test]
fn convert_matches_fill_across_passes() {
    let channels = 3;
    let mut expected = vec![0.0f32; channels * 1000];
    let want = fill(&mut expected, channels, &mut player());

    let mut out = vec![0i16; expected.len()];
    let mut passes = Vec::new();
    let got = convert(&mut out, channels, &mut player(), &mut |events| {
        passes.push(events.to_vec());
    });

    assert_eq!(got, want);
    let converted: Vec<i16> = expected.iter().map(|&s| i16::from_sample(s)).collect();
    assert_eq!(out, converted);
    assert_eq!(passes, vec![vec![0, 1], vec![0, 0], vec![0, 0]]);
}

fn overrun() -> Tally {
    Tally {
        frames: 48,
        output_tee_dropped: 2,
        ..Tally::default()
    }
}

#[test]
fn an_overrun_and_a_full_output_tee_are_faults() {
    let stats = Stats::default();
    let mut faults = Faults::new(64);
    let mut tx = faults.ring();
    // 48 frames at 48 kHz is a 1000 µs deadline
    account(&stats, &mut tx, &overrun(), 1500, 5000, 48_000);
    faults.drain();
    assert_eq!(
        faults.last(),
        Some(Fault::Overrun {
            stream: StreamName::OutputAudio,
            used_us: 1500,
            budget_us: 1000
        })
    );
    assert_eq!(stats.snapshot().overruns, 1);
}

// 240 frames at 48 kHz is a 5000 µs deadline, so no overrun either
#[test]
fn a_callback_that_uses_more_than_was_queued_has_a_negative_margin() {
    let stats = Stats::default();
    let mut faults = Faults::new(64);
    let mut tx = faults.ring();
    let tally = Tally {
        frames: 240,
        ..Tally::default()
    };
    account(&stats, &mut tx, &tally, 2500, 2000, 48_000);
    assert_eq!(stats.snapshot().margin_us_min, Some(-500));
}

// before the device starts, cpal's first callbacks fill with nothing queued
#[test]
fn a_callback_with_nothing_queued_records_no_margin() {
    let stats = Stats::default();
    let mut faults = Faults::new(64);
    let mut tx = faults.ring();
    account(&stats, &mut tx, &Tally::default(), 500, 0, 48_000);
    assert_eq!(stats.snapshot().margin_us_min, None);
}

#[test]
fn the_smallest_margin_resets_with_each_snapshot() {
    let stats = Stats::default();
    let mut faults = Faults::new(64);
    let mut tx = faults.ring();
    let tally = Tally {
        frames: 48,
        ..Tally::default()
    };
    account(&stats, &mut tx, &tally, 200, 1000, 48_000);
    account(&stats, &mut tx, &tally, 700, 1000, 48_000);
    account(&stats, &mut tx, &tally, 400, 1000, 48_000);
    assert_eq!(stats.snapshot().margin_us_min, Some(300));
    assert_eq!(stats.snapshot().margin_us_min, None);
}

// a full ring loses the record, and the count still moves
#[test]
fn faults_never_allocate_whether_the_ring_has_room_or_is_full() {
    let stats = Stats::default();
    let mut faults = Faults::new(64);
    let mut tx = faults.ring();
    let tally = overrun();
    let error = cpal::Error::new(cpal::ErrorKind::Xrun);
    let room = tx.slots();
    let info = allocation_counter::measure(|| {
        for _ in 0..room {
            account(&stats, &mut tx, &tally, 1500, 5000, 48_000);
            stream_error(&stats, &mut tx, &error, StreamName::OutputAudio);
        }
    });
    assert_eq!(info.count_total, 0);
    assert_eq!(tx.slots(), 0);
    assert_eq!(stats.snapshot().overruns, room as u64);
    assert_eq!(stats.snapshot().errors, room as u64);
}

#[test]
fn a_slot_is_taken_back_from_a_callback_that_stopped() {
    let slot = Slot::new(7);
    // the stalled stream's callback, holding its clone but never called
    let stalled = slot.clone();
    assert_eq!(slot.take(), Some(7));
    // were it called again, it would find nothing to render
    assert!(stalled.0.try_lock().unwrap().is_none());
}

#[test]
fn a_slot_a_callback_has_locked_is_not_taken() {
    let slot = Slot::new(7);
    let callback = slot.clone();
    let held = callback.0.try_lock().unwrap();
    assert_eq!(slot.take(), None);
    drop(held);
    assert_eq!(slot.take(), Some(7));
}

#[test]
fn a_clean_callback_ends_an_underrun_streak() {
    let stats = Stats::default();
    let mut faults = Faults::new(64);
    let mut tx = faults.ring();
    let xrun = cpal::Error::new(cpal::ErrorKind::Xrun);
    stream_error(&stats, &mut tx, &xrun, StreamName::OutputAudio);
    stream_error(&stats, &mut tx, &xrun, StreamName::OutputAudio);
    assert_eq!(stats.streak.load(Ordering::Relaxed), 2);
    account(&stats, &mut tx, &Tally::default(), 10, 5000, 48_000);
    stream_error(&stats, &mut tx, &xrun, StreamName::OutputAudio);
    faults.drain();
    assert!(matches!(
        faults.last(),
        Some(Fault::Underrun {
            streak: 1,
            last_callback_us: 10,
            ..
        })
    ));
}

#[test]
fn an_output_needs_one_to_scratch_channels() {
    for bad in [0, SCRATCH as u16 + 1] {
        let Err(Error::Channels { channels, max }) = channels(bad) else {
            panic!("{bad} channels opened");
        };
        assert_eq!((channels, max), (bad, SCRATCH));
    }
    assert_eq!(channels(1).ok(), Some(1));
    assert_eq!(channels(SCRATCH as u16).ok(), Some(SCRATCH));
}

#[test]
fn instrument_and_output_tee_drops_are_counted_apart() {
    let stats = Stats::default();
    let mut faults = Faults::new(64);
    let mut tx = faults.ring();
    let instrument = Tally {
        frames: 48,
        instrument_tee_dropped: 3,
        ..Tally::default()
    };
    account(&stats, &mut tx, &instrument, 10, 5000, 48_000);
    faults.drain();
    assert_eq!(
        faults.last(),
        Some(Fault::InstrumentTeeDropped { frames: 3 })
    );
    let snap = stats.snapshot();
    assert_eq!(
        (snap.instrument_tee_dropped, snap.output_tee_dropped),
        (3, 0)
    );

    let output = Tally {
        frames: 48,
        output_tee_dropped: 2,
        ..Tally::default()
    };
    account(&stats, &mut tx, &output, 10, 5000, 48_000);
    faults.drain();
    assert_eq!(
        faults.last(),
        Some(Fault::OutputAudioTeeDropped { frames: 2 })
    );
    let snap = stats.snapshot();
    assert_eq!(
        (snap.instrument_tee_dropped, snap.output_tee_dropped),
        (3, 2)
    );
}
