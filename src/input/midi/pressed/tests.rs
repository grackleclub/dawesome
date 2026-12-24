use super::*;

fn on(note: u8) -> Event {
    Event::NoteOn {
        instrument: 0,
        note,
        velocity: 100,
        root: None,
    }
}

fn off(note: u8) -> Event {
    Event::NoteOff {
        instrument: 0,
        note,
    }
}

fn notes(held: Held) -> Vec<u8> {
    held.notes[..held.len]
        .iter()
        .map(|&(_, note)| note)
        .collect()
}

#[test]
fn lists_held_notes_newest_first() {
    let pressed = Pressed::new(1);
    pressed.note(0, on(60));
    pressed.note(0, on(64));
    pressed.note(0, on(67));
    pressed.note(0, off(64));
    let held = pressed.held(0);
    assert_eq!(notes(held), [67, 60]);
    assert_eq!(held.total, 2);
}

#[test]
fn a_repress_moves_a_note_to_the_front() {
    let pressed = Pressed::new(1);
    pressed.note(0, on(60));
    pressed.note(0, on(64));
    pressed.note(0, on(60));
    assert_eq!(notes(pressed.held(0)), [60, 64]);
}

#[test]
fn inputs_keep_their_own_notes() {
    let pressed = Pressed::new(2);
    pressed.note(0, on(60));
    pressed.note(1, on(72));
    assert_eq!(notes(pressed.held(0)), [60]);
    assert_eq!(notes(pressed.held(1)), [72]);
    assert_eq!(pressed.held(2), Held::default());
}

#[test]
fn counts_past_what_it_lists() {
    let pressed = Pressed::new(1);
    for note in 0..20 {
        pressed.note(0, on(note));
    }
    let held = pressed.held(0);
    assert_eq!(held.len, HELD);
    assert_eq!(held.total, 20);
    assert_eq!(held.notes[0].1, 19);
}
