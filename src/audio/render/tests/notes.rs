use super::*;

#[test]
fn a_live_feed_drains_the_queue() {
    let (mut tx, rx) = rtrb::RingBuffer::<Event>::new(8);
    let mut player = Player::new(live(vec![flat_instrument()], rx), freqs(), 4.0);

    // nothing queued yet, so silence
    assert_eq!(player.next(), 0.0);

    tx.push(Event::NoteOn {
        instrument: 0,
        note: 1,
        velocity: 127,
        root: None,
    })
    .unwrap();
    assert_eq!(player.next(), 0.25); // wave[0], envelope held at 1.0

    tx.push(Event::NoteOff {
        instrument: 0,
        note: 1,
    })
    .unwrap();
    // release is empty in flat_instrument, so the note goes straight to Done
    assert_eq!(player.next(), 0.0);
}

#[test]
fn a_noteoff_for_a_note_that_is_not_sounding_is_ignored() {
    let (mut tx, rx) = rtrb::RingBuffer::<Event>::new(8);
    let mut player = Player::new(live(vec![flat_instrument()], rx), freqs(), 4.0);

    tx.push(Event::NoteOn {
        instrument: 0,
        note: 1,
        velocity: 127,
        root: None,
    })
    .unwrap();
    assert_eq!(player.next(), 0.25);

    // a stale release from a key that was already stolen must not cut the
    // note that is actually sounding
    tx.push(Event::NoteOff {
        instrument: 0,
        note: 99,
    })
    .unwrap();
    assert_eq!(player.next(), 0.5); // still playing, advanced one entry
}

#[test]
fn velocity_zero_means_note_off() {
    let (mut tx, rx) = rtrb::RingBuffer::<Event>::new(8);
    let mut player = Player::new(live(vec![flat_instrument()], rx), freqs(), 4.0);

    tx.push(Event::NoteOn {
        instrument: 0,
        note: 1,
        velocity: 127,
        root: None,
    })
    .unwrap();
    assert_eq!(player.next(), 0.25);

    // the MIDI convention: a note-on at velocity 0 releases
    tx.push(Event::NoteOn {
        instrument: 0,
        note: 1,
        velocity: 0,
        root: None,
    })
    .unwrap();
    assert_eq!(player.next(), 0.0);
}

#[test]
fn velocity_scales_the_output() {
    let (mut tx, rx) = rtrb::RingBuffer::<Event>::new(8);
    let mut player = Player::new(live(vec![flat_instrument()], rx), freqs(), 4.0);

    tx.push(Event::NoteOn {
        instrument: 0,
        note: 1,
        velocity: 64,
        root: None,
    })
    .unwrap();
    // wave[0] is 0.25, envelope 1.0, velocity 64/127
    let expected = 0.25 * (64.0 / 127.0);
    assert!((player.next() - expected).abs() < 1e-6);
}

#[test]
fn a_retrigger_continues_the_waveform() {
    let (mut tx, mut player) = pooled(1);
    tx.push(on(1)).unwrap();
    player.next();
    player.next(); // advance into the table

    // the retrigger keeps the phase, so this is wave[2], not wave[0]
    tx.push(on(1)).unwrap();
    assert_eq!(player.next(), 0.75);
}

fn rising() -> Instrument {
    Parts {
        attack: stage(&[0.0, 0.25, 0.5, 0.75]),
        ..parts()
    }
    .build()
}

#[test]
fn take_over_resumes_attack_at_the_handed_over_level() {
    let mut from = Note::new(Arc::new(rising()), 1.0, 1.0, 4.0, None);
    from.level = 0.5;
    from.phase = 0.3;

    let mut note = Note::new(Arc::new(rising()), 2.0, 1.0, 4.0, None);
    note.take_over(&from);
    assert_eq!(note.phase, 0.3);
    assert_eq!(note.envelope(), 0.5); // attack[2], not attack[0]
}

#[test]
fn take_over_matches_audible_level_across_velocities() {
    let mut from = Note::new(Arc::new(rising()), 1.0, 0.5, 4.0, None);
    from.level = 0.5; // audible at 0.5 × 0.5 = 0.25

    let mut note = Note::new(Arc::new(rising()), 1.0, 1.0, 4.0, None);
    note.take_over(&from);
    assert_eq!(note.envelope(), 0.25); // 0.25 × 1.0 matches
}

#[test]
fn a_soft_note_stealing_a_loud_one_eases_down() {
    let mut from = Note::new(Arc::new(rising()), 1.0, 1.0, 4.0, None);
    from.level = 0.7; // sustaining at full velocity
    from.phase = 0.25; // wave[1] = 1.0, so samples read as env × velocity

    let soft = 40.0 / 127.0;
    let mut note = Note::new(Arc::new(rising()), 0.0, soft, 4.0, None);
    note.take_over(&from);

    // 0.7 is above anything the soft note's envelope can reach, so
    // velocity carries it; the first sample matches, with no drop
    assert!((note.next() - 0.7).abs() < 1e-6);
    // the steal glide is under one sample at this rate, so it lands at once
    assert_eq!(note.velocity, soft);
}

#[test]
fn take_over_with_no_attack_eases_up_from_the_handed_over_level() {
    let instrument = Parts {
        attack: stage(&[]),
        ..parts()
    }
    .build();
    let mut from = Note::new(Arc::new(rising()), 1.0, 1.0, 4.0, None);
    from.level = 0.2;
    from.phase = 0.25;

    let mut note = Note::new(Arc::new(instrument), 0.0, 1.0, 4.0, None);
    note.take_over(&from);
    // decay starts at 1.0, so velocity starts at 0.2 instead of jumping
    assert!((note.next() - 0.2).abs() < 1e-6);
    assert_eq!(note.velocity, 1.0);
}

/// Two rows: root 0 plays note 1 at 1 Hz, root 1 at 2 Hz; every other
/// note barely moves.
fn two_roots() -> Freqs {
    let mut rows = [[1e-6; 128]; 2];
    rows[0][1] = 1.0;
    rows[1][1] = 2.0;
    Freqs::rooted(rows.to_vec(), 0).unwrap()
}

fn first_two(instrument: Instrument, freqs: Freqs, event: Event) -> [f32; 2] {
    let (mut tx, rx) = rtrb::RingBuffer::<Event>::new(8);
    let mut player = Player::new(live(vec![instrument], rx), freqs, 4.0);
    tx.push(event).unwrap();
    [player.next(), player.next()]
}

fn rooted(note: u8, root: Option<u8>) -> Event {
    Event::NoteOn {
        instrument: 0,
        note,
        velocity: 127,
        root,
    }
}

#[test]
fn a_note_sounds_from_its_own_root() {
    let at = |root| first_two(flat_instrument(), two_roots(), rooted(1, root));
    // a quarter of the table per sample at 1 Hz, half at 2 Hz
    assert_eq!(at(None), [0.25, 0.5]);
    assert_eq!(at(Some(0)), [0.25, 0.5]);
    assert_eq!(at(Some(1)), [0.25, 0.75]);
    // roots a row count apart share a row
    assert_eq!(at(Some(3)), [0.25, 0.75]);
}

#[test]
fn a_transposed_instrument_moves_its_note_and_root() {
    // written 0, sounding 1, from the scene's root 0 moved to 1
    let up = first_two(
        flat_instrument().transposed(1),
        two_roots(),
        rooted(0, None),
    );
    assert_eq!(up, [0.25, 0.75]);
    let down = first_two(flat_instrument().transposed(-2), freqs(), on(3));
    assert_eq!(down, [0.25, 0.5]);
    // below MIDI's range nothing sounds
    let under = first_two(flat_instrument().transposed(-2), freqs(), on(1));
    assert_eq!(under, [0.0, 0.0]);
}
