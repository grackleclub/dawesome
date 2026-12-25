use super::*;

fn drain(output_tee: &mut Tee) -> Vec<f32> {
    std::iter::from_fn(|| output_tee.samples.pop().ok()).collect()
}

#[test]
fn the_output_tee_gets_every_channel_of_every_frame() {
    let (tx, mut rx) = tee(4, 2);
    let mut player = player(flat_instrument()).with_output_tee(tx);
    let mut out = [0.0f32; 8];
    let tally = fill(&mut out, 2, &mut player);

    assert_eq!(tally.output_tee_dropped, 0);
    assert_eq!(rx.channels, 2);
    assert_eq!(drain(&mut rx), out);
}

// a reader that never reads must cost the callback frames, not time
#[test]
fn a_full_output_tee_drops_and_counts_frames() {
    let (tx, mut rx) = tee(3, 2);
    let mut player = player(flat_instrument()).with_output_tee(tx);
    let mut out = [0.0f32; 8];

    assert_eq!(fill(&mut out, 2, &mut player).output_tee_dropped, 1);
    assert_eq!(fill(&mut out, 2, &mut player).output_tee_dropped, 4);
    assert_eq!(drain(&mut rx), [0.25, 0.25, 0.5, 0.5, 0.75, 0.75]);
}

// five slots hold two stereo frames and one spare sample, which must
// stay empty or every frame after it reads with its channels swapped
#[test]
fn the_output_tee_never_takes_part_of_a_frame() {
    let (tx, samples) = rtrb::RingBuffer::new(5);
    let mut rx = Tee {
        samples,
        channels: 2,
    };
    let mut player = player(flat_instrument()).with_output_tee(tx);
    let mut out = [0.0f32; 8];

    assert_eq!(fill(&mut out, 2, &mut player).output_tee_dropped, 2);
    assert_eq!(drain(&mut rx), [0.25, 0.25, 0.5, 0.5]);
}

#[test]
fn fill_with_an_output_tee_never_allocates() {
    let (tx, _rx) = tee(3, 2);
    let mut player = player(flat_instrument()).with_output_tee(tx);
    let mut out = [0.0f32; 8];
    let info = allocation_counter::measure(|| {
        // room for three frames, then room for none
        fill(&mut out, 2, &mut player);
        fill(&mut out, 2, &mut player);
    });
    assert_eq!(info.count_total, 0);
}

#[test]
fn fill_writes_one_sample_across_every_channel() {
    let mut out = [0.0f32; 8];
    let tally = fill(&mut out, 2, &mut player(flat_instrument()));

    assert_eq!(tally.frames, 4);
    // each pair is one frame: both channels carry the same sample
    assert_eq!(out, [0.25, 0.25, 0.5, 0.5, 0.75, 0.75, 1.0, 1.0]);
}

// splitting the buffer at each event must sound the same as reading the
// feed before every sample: events mid-buffer, two on one sample, one on
// a buffer's first sample, and one on its last
#[test]
fn fill_splits_the_buffer_at_each_timeline_event() {
    let on = |note| Event::NoteOn {
        instrument: 0,
        note,
        velocity: 127,
        root: None,
    };
    let off = |note| Event::NoteOff {
        instrument: 0,
        note,
    };
    let timeline = || Timeline {
        instruments: vec![flat_instrument()],
        events: vec![(1, on(1)), (3, off(1)), (3, on(2)), (5, off(2)), (8, on(1))],
        total_samples: 12,
    };
    let mut hz = hz();
    hz[2] = 2.0;
    let freqs = Freqs::unchecked(hz);

    let mut stepped = Player::new(Feed::Timeline(timeline()), freqs.clone(), 4.0);
    let expected: Vec<f32> = (0..12).map(|_| stepped.next()).collect();

    let mut split = Player::new(Feed::Timeline(timeline()), freqs, 4.0);
    let mut out = Vec::new();
    for frames in [5, 1, 3, 3] {
        let mut buffer = vec![9.0; frames];
        fill(&mut buffer, 1, &mut split);
        out.extend(buffer);
    }
    assert_eq!(out, expected);
}

// live events carry no time stamp, so all of them land on a callback's
// first frame
#[test]
fn fill_plays_live_events_from_the_first_frame() {
    let (mut tx, rx) = rtrb::RingBuffer::<Event>::new(8);
    let mut player = Player::new(live(vec![flat_instrument()], rx), freqs(), 4.0);
    tx.push(Event::NoteOn {
        instrument: 0,
        note: 1,
        velocity: 127,
        root: None,
    })
    .unwrap();

    let mut out = [0.0f32; 4];
    fill(&mut out, 1, &mut player);
    assert_eq!(out, [0.25, 0.5, 0.75, 1.0]);
}

#[test]
fn fill_handles_mono_and_four_channels() {
    let mut mono = [0.0f32; 4];
    assert_eq!(fill(&mut mono, 1, &mut player(flat_instrument())).frames, 4);
    assert_eq!(mono, [0.25, 0.5, 0.75, 1.0]);

    let mut quad = [0.0f32; 8];
    assert_eq!(fill(&mut quad, 4, &mut player(flat_instrument())).frames, 2);
    assert_eq!(quad, [0.25, 0.25, 0.25, 0.25, 0.5, 0.5, 0.5, 0.5]);
}

#[test]
fn fill_tracks_peak_and_clipping() {
    let instrument = Parts {
        wave: vec![0.5, -2.0, 1.5, 0.1].into(),
        ..flat()
    }
    .unchecked();

    let mut out = [0.0f32; 8];
    let tally = fill(&mut out, 2, &mut player(instrument));

    assert_eq!(tally.frames, 4);
    // -2.0 and 1.5 are written at full scale
    assert_eq!(out, [0.5, 0.5, -1.0, -1.0, 1.0, 1.0, 0.1, 0.1]);
    assert_eq!(tally.clipped, 2); // -2.0 and 1.5 both exceed full scale
    assert_eq!(tally.peak, 2.0); // absolute and pre-clamp, so -2.0 wins
}

#[test]
fn fill_drops_non_finite_samples() {
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let instrument = Parts {
            wave: vec![0.5, bad, 0.25, 0.75].into(),
            ..flat()
        }
        .unchecked();

        let mut out = [0.0f32; 4];
        let tally = fill(&mut out, 1, &mut player(instrument));

        // wave[0] interpolates toward wave[1] with a weight of zero, and
        // a non-finite value times zero is NaN, so two samples are bad
        assert_eq!(out, [0.0, 0.0, 0.25, 0.75], "for {bad}");
        assert_eq!(tally.non_finite, 2, "for {bad}");
        assert_eq!(tally.clipped, 0, "for {bad}");
        assert_eq!(tally.peak, 0.75, "for {bad}");
    }
}

// Without the reset the filter state stays NaN, so every later sample
// would be dropped as well.
#[test]
fn the_filter_recovers_after_a_non_finite_sample() {
    let (mut tx, rx) = rtrb::RingBuffer::<Event>::new(8);
    let broken = Parts {
        wave: vec![0.5, f32::NAN, 0.25, 0.75].into(),
        ..flat()
    }
    .unchecked();
    let lowpass = Filter {
        kind: Kind::Lowpass,
        cutoff: 20000.0, // clamps just below Nyquist
        damping: core::f32::consts::SQRT_2,
        root: 1.0,
        cutoff_mod: None,
        glide: std::time::Duration::from_millis(5),
    };
    let instruments = vec![broken, flat_instrument()];
    let mut player = Player::new(live(instruments, rx), freqs(), 4.0)
        .with_effects(vec![Link::Filter(lowpass)], BUDGET);

    tx.push(on(1)).unwrap();
    let mut out = [0.0f32; 4];
    assert_eq!(fill(&mut out, 1, &mut player).non_finite, 2);

    // the broken note reads NaN once more as it ends, and after that only
    // the clean instrument sounds
    tx.push(off(1)).unwrap();
    tx.push(Event::NoteOn {
        instrument: 1,
        note: 1,
        velocity: 127,
        root: None,
    })
    .unwrap();
    let mut out = [0.0f32; 8];
    let tally = fill(&mut out, 1, &mut player);

    assert_eq!(tally.non_finite, 1);
    assert_eq!(out[0], 0.0);
    for &y in &out[1..] {
        assert!(y.is_finite() && y != 0.0 && y.abs() <= CLIP, "{out:?}");
    }
}

#[test]
fn fill_clamps_summed_voices_to_full_scale() {
    let (mut tx, rx) = rtrb::RingBuffer::<Event>::new(8);
    let loud = || {
        Parts {
            wave: vec![1.0, -1.0, 1.0, -1.0].into(),
            ..flat()
        }
        .build()
    };
    let mut player = Player::new(live(vec![loud(), loud()], rx), freqs(), 4.0);

    // two mono instruments add with no scaling, so every sample is 2.0
    // or -2.0 before the clamp
    tx.push(on(1)).unwrap();
    tx.push(Event::NoteOn {
        instrument: 1,
        note: 1,
        velocity: 127,
        root: None,
    })
    .unwrap();
    let mut out = [0.0f32; 4];
    let tally = fill(&mut out, 1, &mut player);

    assert_eq!(out, [1.0, -1.0, 1.0, -1.0]);
    assert_eq!(tally.clipped, 4);
    assert_eq!(tally.peak, 2.0);
}

#[test]
fn fill_leaves_a_short_trailing_frame_partially_written() {
    // cpal should always hand over whole frames; this pins the behavior
    // if it ever does not
    let mut out = [0.0f32; 5];
    let tally = fill(&mut out, 2, &mut player(flat_instrument()));

    assert_eq!(tally.frames, 3); // two full frames plus a short one
    assert_eq!(out, [0.25, 0.25, 0.5, 0.5, 0.75]);
}

#[test]
fn phase_advances_by_frequency_over_sample_rate() {
    let mut note = Note::new(Arc::new(instrument()), 440.0, 1.0, 48000.0, None);
    assert!((note.step - 440.0 / 48000.0).abs() < 1e-9);

    let before = note.phase;
    note.next();
    assert!((note.phase - before - note.step).abs() < 1e-6);
}

#[test]
fn live_rings_drain_in_order_and_count_apart() {
    let (mut keys, keys_rx) = rtrb::RingBuffer::<Event>::new(8);
    let (mut midi, midi_rx) = rtrb::RingBuffer::<Event>::new(8);
    let feed = Feed::Live {
        instruments: vec![flat_instrument()],
        events: vec![keys_rx, midi_rx],
    };
    let mut player = Player::new(feed, freqs(), 4.0);
    let on = Event::NoteOn {
        instrument: 0,
        note: 1,
        velocity: 127,
        root: None,
    };
    let off = Event::NoteOff {
        instrument: 0,
        note: 1,
    };

    // MIDI's ring is read after the keyboard's, so its note-off lands last
    keys.push(on).unwrap();
    midi.push(on).unwrap();
    midi.push(off).unwrap();
    player.apply_due();
    assert_eq!(player.applied(), [1, 2]);
    assert_eq!(player.render(), 0.0);
}

#[test]
fn each_pool_tee_hears_only_its_own_instrument() {
    let (a_tx, mut a) = tee(256, 1);
    let (b_tx, mut b) = tee(256, 1);
    let mut player = two_instrument_player_with_note_on(1).with_pool_tees(vec![a_tx, b_tx]);
    let mut out = vec![0.0; 128];
    fill(&mut out, 2, &mut player);
    assert_eq!(a.samples.slots(), 64);
    assert_eq!(b.samples.slots(), 64);
    assert!(drain(&mut a).iter().all(|s| *s == 0.0));
    assert!(drain(&mut b).iter().any(|s| *s != 0.0));
}

#[test]
fn pool_tees_leave_the_output_unchanged() {
    let mut plain = two_instrument_player_with_note_on(1);
    let mut tapped =
        two_instrument_player_with_note_on(1).with_pool_tees(vec![tee(256, 1).0, tee(256, 1).0]);
    let (mut x, mut y) = (vec![0.0; 128], vec![0.0; 128]);
    fill(&mut x, 2, &mut plain);
    fill(&mut y, 2, &mut tapped);
    assert_eq!(x, y);
}

#[test]
fn a_full_pool_tee_counts_its_dropped_frames() {
    let (tx, _rx) = tee(16, 1);
    let mut player = two_instrument_player_with_note_on(0).with_pool_tees(vec![tx]);
    let mut out = vec![0.0; 128];
    let tally = fill(&mut out, 2, &mut player);
    assert_eq!(tally.instrument_tee_dropped, 64 - 16);
    assert_eq!(tally.output_tee_dropped, 0);
}

#[test]
fn an_unread_pool_tee_counts_the_frames_it_has_no_room_for() {
    let (tx, _rx) = tee(16, 1);
    let mut player = two_instrument_player_with_note_on(0).with_pool_tees(vec![tx]);
    let mut out = vec![0.0; 128];
    let first = fill(&mut out, 2, &mut player);
    let second = fill(&mut out, 2, &mut player);
    assert_eq!(
        first.instrument_tee_dropped + second.instrument_tee_dropped,
        2 * 64 - 16
    );
}

#[test]
fn fill_with_pool_tees_never_allocates() {
    let mut player =
        two_instrument_player_with_note_on(0).with_pool_tees(vec![tee(16, 1).0, tee(16, 1).0]);
    let mut out = vec![0.0; 128];
    let info = allocation_counter::measure(|| {
        fill(&mut out, 2, &mut player);
        fill(&mut out, 2, &mut player);
    });
    assert_eq!(info.count_total, 0);
}

// an empty f32 sum is -0.0, so a player with no pools must keep that sign
#[test]
fn a_poolless_player_sums_to_the_same_bits_as_before_pool_tees() {
    let mut player = Player::new(
        Feed::Timeline(Timeline {
            instruments: vec![],
            events: vec![],
            total_samples: 1,
        }),
        freqs(),
        4.0,
    );
    let want: f32 = player.pools.iter_mut().map(Pool::next).sum();
    assert_eq!(want.to_bits(), (-0.0f32).to_bits());
    assert_eq!(player.render().to_bits(), want.to_bits());
}

#[test]
fn a_silent_player_sums_to_the_same_bits_as_before_pool_tees() {
    let mut player = two_instrument_player_with_note_on(0);
    let want: f32 = player.pools.iter_mut().map(Pool::next).sum();
    let mut tapped =
        two_instrument_player_with_note_on(0).with_pool_tees(vec![tee(8, 1).0, tee(8, 1).0]);
    assert_eq!(tapped.render().to_bits(), want.to_bits());
}

#[test]
fn a_muted_output_is_silent_after_its_ramp_while_its_tee_still_reads() {
    let flag = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let (tx, mut rx) = tee(8, 2);
    let mut player = player(flat_instrument())
        .with_output_tee(tx)
        .with_mute(Arc::clone(&flag), Duration::from_millis(5));
    let mut out = [0.0f32; 8];
    fill(&mut out, 2, &mut player);

    // at 4 Hz the ramp is one frame
    assert_eq!(out, [0.0; 8]);
    assert_eq!(drain(&mut rx), [0.25, 0.25, 0.5, 0.5, 0.75, 0.75, 1.0, 1.0]);

    flag.store(false, std::sync::atomic::Ordering::Relaxed);
    fill(&mut out, 2, &mut player);
    assert_eq!(out, drain(&mut rx)[..]);
    assert!(out.iter().any(|&sample| sample != 0.0));
}

#[test]
fn the_output_fades_over_the_frames_its_setting_lasts() {
    let flag = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let (tx, mut rx) = tee(8, 2);
    // a second at 4 Hz is four frames
    let mut player = player(flat_instrument())
        .with_output_tee(tx)
        .with_mute(Arc::clone(&flag), Duration::from_secs(1));
    let mut out = [0.0f32; 8];
    fill(&mut out, 2, &mut player);

    let gains = [0.75, 0.75, 0.5, 0.5, 0.25, 0.25, 0.0, 0.0];
    let want: Vec<f32> = drain(&mut rx)
        .iter()
        .zip(gains)
        .map(|(s, g)| s * g)
        .collect();
    assert_eq!(out, want[..]);
}

#[test]
fn fill_with_a_mute_never_allocates() {
    let flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let mut player =
        player(flat_instrument()).with_mute(Arc::clone(&flag), Duration::from_millis(5));
    let mut out = [0.0f32; 8];
    let info = allocation_counter::measure(|| {
        fill(&mut out, 2, &mut player);
        flag.store(true, std::sync::atomic::Ordering::Relaxed);
        fill(&mut out, 2, &mut player);
        fill(&mut out, 2, &mut player);
        flag.store(false, std::sync::atomic::Ordering::Relaxed);
        fill(&mut out, 2, &mut player);
    });
    assert_eq!(info.count_total, 0);
}

#[test]
fn output_and_instrument_tee_drops_are_counted_apart() {
    let (output_tx, _output) = tee(3, 2);
    let (pool_tx, _pool) = tee(16, 1);
    let mut player = two_instrument_player_with_note_on(0)
        .with_output_tee(output_tx)
        .with_pool_tees(vec![pool_tx]);
    let mut out = vec![0.0; 128];
    let tally = fill(&mut out, 2, &mut player);
    assert_eq!(tally.output_tee_dropped, 64 - 3);
    assert_eq!(tally.instrument_tee_dropped, 64 - 16);
}

/// One voice holding a note, its tap, and its mute fading over four frames.
fn muted_voice(muted: bool) -> (Arc<std::sync::atomic::AtomicBool>, Tee, Player) {
    let flag = Arc::new(std::sync::atomic::AtomicBool::new(muted));
    let (tx, rx) = tee(64, 1);
    // a second at 4 Hz is four frames
    let player = player(flat_instrument())
        .with_pool_tees(vec![tx])
        .with_voice_mutes(vec![Arc::clone(&flag)], Duration::from_secs(1));
    (flag, rx, player)
}

/// Each frame's gain on the voice's send: the mix over its tap.
fn gains(out: &[f32], tap: &[f32]) -> Vec<f32> {
    out.iter().zip(tap).map(|(out, tap)| out / tap).collect()
}

#[test]
fn a_muted_voices_tap_still_reads_while_the_mix_falls_silent() {
    let (_, mut rx, mut player) = muted_voice(true);
    let mut out = [0.0f32; 16];
    fill(&mut out, 1, &mut player);
    let tap = drain(&mut rx);
    assert_eq!(tap.len(), 16);
    assert!(tap.iter().all(|&sample| sample != 0.0), "{tap:?}");
    assert_eq!(&gains(&out, &tap)[..4], [0.75, 0.5, 0.25, 0.0]);
    assert_eq!(out[4..], [0.0; 12]);
}

#[test]
fn unmuting_brings_a_held_note_back() {
    let (flag, mut rx, mut player) = muted_voice(true);
    let mut out = [0.0f32; 16];
    fill(&mut out, 1, &mut player);
    drain(&mut rx);
    flag.store(false, std::sync::atomic::Ordering::Relaxed);
    fill(&mut out, 1, &mut player);
    let tap = drain(&mut rx);
    assert_eq!(&gains(&out, &tap)[..4], [0.25, 0.5, 0.75, 1.0]);
    assert_eq!(out[4..], tap[4..]);
}

#[test]
fn a_voice_mute_and_unmute_never_step_more_than_one_fade_step() {
    let (flag, mut rx, mut player) = muted_voice(false);
    let mut seen = vec![1.0];
    for muted in [true, false, true, false] {
        flag.store(muted, std::sync::atomic::Ordering::Relaxed);
        // a buffer shorter than the fade, so it turns mid-fade
        let mut out = [0.0f32; 3];
        fill(&mut out, 1, &mut player);
        seen.extend(gains(&out, &drain(&mut rx)));
    }
    for pair in seen.windows(2) {
        assert!((pair[1] - pair[0]).abs() <= 0.25 + f32::EPSILON, "{seen:?}");
    }
    assert!(seen.iter().any(|&gain| gain < 0.5), "{seen:?}");
}

#[test]
fn fill_with_voice_mutes_never_allocates() {
    let (flag, _rx, mut player) = muted_voice(false);
    let mut out = [0.0f32; 8];
    let info = allocation_counter::measure(|| {
        fill(&mut out, 1, &mut player);
        flag.store(true, std::sync::atomic::Ordering::Relaxed);
        fill(&mut out, 1, &mut player);
        fill(&mut out, 1, &mut player);
    });
    assert_eq!(info.count_total, 0);
}
