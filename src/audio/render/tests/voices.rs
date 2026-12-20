use super::*;

fn pitches(player: &Player) -> Vec<Option<u8>> {
    let voices = &player.pools[0].voices;
    voices.iter().map(|v| v.as_ref().map(|v| v.pitch)).collect()
}

#[test]
fn a_pool_is_scaled_by_one_over_root_voice_count() {
    let (mut tx, mut player) = pooled(4);
    tx.push(on(2)).unwrap();
    assert_eq!(player.next(), 0.25 * 0.5);
}

#[test]
fn two_pitches_sound_together() {
    let (mut tx, mut player) = pooled(2);
    tx.push(on(1)).unwrap();
    player.next();

    tx.push(on(2)).unwrap();
    // note 1 has moved on to wave[1]; note 2 adds its wave[0]
    let gain = 1.0 / 2.0f32.sqrt();
    assert!((player.next() - (0.5 + 0.25) * gain).abs() < 1e-6);
    assert_eq!(pitches(&player), vec![Some(1), Some(2)]);
}

#[test]
fn a_retrigger_reuses_its_voice_with_room_to_spare() {
    let (mut tx, mut player) = pooled(2);
    tx.push(on(1)).unwrap();
    player.next();
    tx.push(on(1)).unwrap();
    player.next();
    assert_eq!(pitches(&player), vec![Some(1), None]);
}

#[test]
fn a_second_release_does_not_restart_the_fade() {
    let (mut tx, rx) = rtrb::RingBuffer::<Event>::new(8);
    let instrument = Parts {
        release: stage(&[0.0, 0.5, 0.75]), // 1.0, 0.5, 0.25
        ..flat()
    };
    let mut player = Player::new(live(vec![instrument.build()], rx), freqs(), 4.0);

    tx.push(on(2)).unwrap();
    player.next();
    tx.push(off(2)).unwrap();
    assert_eq!(player.next(), 0.25); // wave[0] × release[0]
    tx.push(off(2)).unwrap();
    assert_eq!(player.next(), 0.25 * 0.5); // release[1], not release[0]
}

#[test]
fn a_retrigger_while_releasing_resumes_from_the_fade() {
    let (mut tx, rx) = rtrb::RingBuffer::<Event>::new(8);
    let instrument = Parts {
        release: stage(&[0.0, 0.5, 0.75]), // 1.0, 0.5, 0.25
        ..flat()
    };
    let mut player = Player::new(live(vec![instrument.build()], rx), freqs(), 4.0);

    tx.push(on(2)).unwrap();
    player.next();
    tx.push(off(2)).unwrap();
    player.next(); // release[0]
    assert_eq!(player.next(), 0.25 * 0.5); // release[1]

    // the retrigger starts at the faded level, not full, then eases up
    tx.push(on(2)).unwrap();
    assert_eq!(player.next(), 0.25 * 0.5);
    assert_eq!(player.next(), 0.25);
    assert!(!player.pools[0].voices[0].as_ref().unwrap().note.releasing());
}

#[test]
fn a_full_pool_steals_the_oldest_voice() {
    let (mut tx, mut player) = pooled(2);
    for note in [1, 2, 3] {
        tx.push(on(note)).unwrap();
        player.next();
    }
    assert_eq!(pitches(&player), vec![Some(3), Some(2)]);

    // note 1 was stolen, so its release finds nothing to cut
    tx.push(off(1)).unwrap();
    player.next();
    assert_eq!(pitches(&player), vec![Some(3), Some(2)]);
}

#[test]
fn a_full_pool_steals_a_releasing_voice_before_an_older_held_one() {
    let (mut tx, rx) = rtrb::RingBuffer::<Event>::new(8);
    let instrument = Parts {
        voice_count: 2,
        release: stage(&[0.0; 16]), // long enough to still be fading
        ..flat()
    };
    let mut player = Player::new(live(vec![instrument.build()], rx), freqs(), 4.0);

    for event in [on(1), on(2), off(2), on(3)] {
        tx.push(event).unwrap();
        player.next();
    }
    assert_eq!(pitches(&player), vec![Some(1), Some(3)]);
}

#[test]
fn a_finished_voice_frees_its_slot() {
    let (mut tx, mut player) = pooled(2);
    tx.push(on(1)).unwrap();
    player.next();

    // flat_instrument has no release, so the note is done at once
    tx.push(off(1)).unwrap();
    player.next();
    assert_eq!(pitches(&player), vec![None, None]);
}

#[test]
fn mono_steals_on_every_new_pitch() {
    let (mut tx, mut player) = pooled(1);
    tx.push(on(1)).unwrap();
    player.next();
    // legato: note 2 takes over note 1's phase, now at wave[1], and
    // holds there because its own frequency is 0
    tx.push(on(2)).unwrap();
    assert_eq!(player.next(), 0.5);
    assert_eq!(player.next(), 0.5);
    assert_eq!(pitches(&player), vec![Some(2)]);
}

#[test]
fn all_notes_off_releases_every_voice_on_its_instrument() {
    let (mut tx, rx) = rtrb::RingBuffer::<Event>::new(8);
    let wide = Parts {
        voice_count: 2,
        ..flat()
    }
    .build();
    let instruments = vec![wide, flat_instrument()];
    let mut player = Player::new(live(instruments, rx), freqs(), 4.0);

    tx.push(on(1)).unwrap();
    tx.push(on(2)).unwrap();
    tx.push(Event::NoteOn {
        instrument: 1,
        note: 2,
        velocity: 127,
        root: None,
    })
    .unwrap();
    player.next();

    // flat_instrument has no release, so released voices free at once
    tx.push(Event::AllNotesOff { instrument: 0 }).unwrap();
    player.next();
    assert_eq!(pitches(&player), vec![None, None]);
    assert!(player.pools[1].voices[0].is_some(), "other instrument kept");
}

// a release stage that All Notes Off would play, so silence on the next
// sample shows it was skipped
#[test]
fn all_sound_off_silences_its_instrument_with_no_release() {
    let (mut tx, rx) = rtrb::RingBuffer::<Event>::new(8);
    let releasing = Parts {
        release: stage(&[0.0, 0.5, 0.75]),
        ..flat()
    }
    .build();
    let instruments = vec![releasing, flat_instrument()];
    let mut player = Player::new(live(instruments, rx), freqs(), 4.0);

    tx.push(on(1)).unwrap();
    tx.push(Event::NoteOn {
        instrument: 1,
        note: 2,
        velocity: 127,
        root: None,
    })
    .unwrap();
    player.next();

    tx.push(Event::AllSoundOff { instrument: 0 }).unwrap();
    player.next();
    assert_eq!(pitches(&player), vec![None]);
    assert!(player.pools[1].voices[0].is_some(), "other instrument kept");
}

#[test]
fn instruments_do_not_share_voices() {
    let (mut tx, rx) = rtrb::RingBuffer::<Event>::new(8);
    let instruments = vec![flat_instrument(), flat_instrument()];
    let mut player = Player::new(live(instruments, rx), freqs(), 4.0);

    tx.push(on(2)).unwrap();
    tx.push(Event::NoteOn {
        instrument: 1,
        note: 2,
        velocity: 127,
        root: None,
    })
    .unwrap();
    // each instrument is mono, but neither steals the other's voice
    assert_eq!(player.next(), 0.5);
}
