use super::*;

fn on(instrument: usize) -> Event {
    Event::NoteOn {
        instrument,
        note: 60,
        velocity: 100,
        root: None,
    }
}

#[test]
fn a_muted_voice_drops_note_on_and_passes_the_rest() {
    let mutes = Mutes::new(2);
    mutes.set_voice(0, true);
    assert!(!mutes.passes(&on(0)));
    assert!(mutes.passes(&on(1)));
    for event in [
        Event::NoteOff {
            instrument: 0,
            note: 60,
        },
        Event::AllNotesOff { instrument: 0 },
        Event::AllSoundOff { instrument: 0 },
    ] {
        assert!(mutes.passes(&event), "{event:?}");
    }
}

#[test]
fn unmuting_a_voice_passes_note_on_again() {
    let mutes = Mutes::new(1);
    mutes.set_voice(0, true);
    mutes.set_voice(0, false);
    assert!(mutes.passes(&on(0)));
}

#[test]
fn the_out_flag_is_shared() {
    let mutes = Mutes::new(0);
    let out = mutes.out();
    mutes.set_out(true);
    assert!(out.load(Ordering::Relaxed));
}
