use std::time::Duration;

use super::*;

const REPEAT: Duration = Duration::from_millis(750);
const DOUBLETAP: Duration = Duration::from_millis(400);
const INSTRUMENT: usize = 0;

fn keyboard(gating: Gating, gate: Duration) -> (Keyboard, Vec<Event>) {
    let keymap = Keymap {
        notes: HashMap::from([('a', 60), ('s', 62), ('A', 72)]),
        name: None,
        note_rows: vec![],
        octave_up: vec![],
        octave_down: vec![],
        stop: vec![Key::Backspace],
        page_up: vec![Key::PageUp],
        page_down: vec![Key::PageDown],
        scroll_top: vec![Key::Home],
        scroll_end: vec![Key::End],
        help: vec![],
        navigate: Default::default(),
        quit: vec![],
        quit_now: vec![Key::Ctrl('c')],
        gate,
        autorepeat: REPEAT,
        doubletap: DOUBLETAP,
        velocity: 100,
        octave: 0,
        octave_low: 4,
        octave_high: 4,
        instruments: vec![INSTRUMENT],
    };
    (Keyboard::new(keymap, gating), Vec::new())
}

fn stroke(key: Key, kind: Kind) -> Stroke {
    Stroke {
        key,
        kind,
        ctrl: false,
    }
}

/// As the session reads a key: the controls first, then the notes.
fn handled(keyboard: &mut Keyboard, stroke: Stroke, out: &mut Vec<Event>) -> Outcome {
    match keyboard.control(stroke, out) {
        Some(outcome) => outcome,
        None => keyboard.handle(stroke, out),
    }
}

fn press(keyboard: &mut Keyboard, out: &mut Vec<Event>, key: Key) {
    handled(keyboard, stroke(key, Kind::Press), out);
}

/// A held-gating keyboard starting at `octave`, with `low` and `high`
/// octaves of room, and `-` and `=` as its octave keys.
fn octaves(octave: i32, low: i32, high: i32) -> (Keyboard, Vec<Event>) {
    let (mut keyboard, out) = keyboard(Gating::Held, Duration::from_millis(200));
    keyboard.keymap.octave = octave;
    keyboard.keymap.octave_low = low;
    keyboard.keymap.octave_high = high;
    keyboard.keymap.octave_down = vec![Key::Char('-')];
    keyboard.keymap.octave_up = vec![Key::Char('=')];
    keyboard.octave = octave;
    (keyboard, out)
}

#[test]
fn the_start_octave_shifts_every_note() {
    let (mut keyboard, mut out) = octaves(-1, 4, 4);
    press(&mut keyboard, &mut out, Key::Char('a'));
    assert_eq!(ons(&mut out), vec![48], "60 an octave down");
    assert_eq!(keyboard.octave(), (-1, true));
}

#[test]
fn the_octave_keys_stop_at_separate_limits() {
    let (mut keyboard, mut out) = octaves(-1, 3, 4);
    for _ in 0..10 {
        press(&mut keyboard, &mut out, Key::Char('-'));
    }
    assert_eq!(keyboard.octave(), (-4, false), "three below the start");
    for _ in 0..10 {
        press(&mut keyboard, &mut out, Key::Char('='));
    }
    assert_eq!(keyboard.octave(), (3, false), "four above the start");
    assert_eq!(keyboard.reach(), (-4, 3));
}

fn release(keyboard: &mut Keyboard, out: &mut Vec<Event>, key: Key) {
    keyboard.handle(stroke(key, Kind::Release), out);
}

fn ons(out: &mut Vec<Event>) -> Vec<u8> {
    drain(out)
        .into_iter()
        .filter_map(|e| match e {
            Event::NoteOn { note, .. } => Some(note),
            _ => None,
        })
        .collect()
}

fn drain(out: &mut Vec<Event>) -> Vec<Event> {
    std::mem::take(out)
}

#[test]
fn fixed_gating_ends_every_note_in_a_chord() {
    let (mut keyboard, mut out) = keyboard(Gating::Fixed, Duration::ZERO);
    press(&mut keyboard, &mut out, Key::Char('a'));
    press(&mut keyboard, &mut out, Key::Char('s'));
    drain(&mut out);

    keyboard.tick(&mut out);
    // HashMap order, so sort before comparing
    let mut offs: Vec<u8> = drain(&mut out)
        .into_iter()
        .filter_map(|e| match e {
            Event::NoteOff { note, .. } => Some(note),
            _ => None,
        })
        .collect();
    offs.sort();
    assert_eq!(offs, vec![60, 62]);
    assert!(keyboard.held.is_empty());
}

#[test]
fn fixed_gating_waits_for_the_deadline() {
    let (mut keyboard, mut out) = keyboard(Gating::Fixed, Duration::from_secs(60));
    press(&mut keyboard, &mut out, Key::Char('a'));
    drain(&mut out);

    keyboard.tick(&mut out);
    assert!(drain(&mut out).is_empty());
}

#[test]
fn panic_releases_everything_once() {
    let (mut keyboard, mut out) = keyboard(Gating::Held, Duration::ZERO);
    press(&mut keyboard, &mut out, Key::Char('a'));
    press(&mut keyboard, &mut out, Key::Char('s'));
    drain(&mut out);

    press(&mut keyboard, &mut out, Key::Backspace);
    assert_eq!(
        drain(&mut out),
        vec![Event::AllNotesOff {
            instrument: INSTRUMENT
        }]
    );
    assert!(keyboard.held.is_empty());
    assert_eq!(keyboard.sounding(), None);
}

#[test]
fn every_connected_instrument_plays_each_key() {
    let (mut keyboard, mut out) = keyboard(Gating::Held, Duration::ZERO);
    keyboard.keymap.instruments = vec![0, 2];
    press(&mut keyboard, &mut out, Key::Char('a'));
    release(&mut keyboard, &mut out, Key::Char('a'));
    press(&mut keyboard, &mut out, Key::Backspace);
    assert_eq!(
        drain(&mut out),
        vec![
            Event::NoteOn {
                instrument: 0,
                note: 60,
                velocity: 100,
                root: None,
            },
            Event::NoteOn {
                instrument: 2,
                note: 60,
                velocity: 100,
                root: None,
            },
            Event::NoteOff {
                instrument: 0,
                note: 60
            },
            Event::NoteOff {
                instrument: 2,
                note: 60
            },
            Event::AllNotesOff { instrument: 0 },
            Event::AllNotesOff { instrument: 2 },
        ]
    );
}

#[test]
fn a_keyboard_connected_to_nothing_plays_nothing() {
    let (mut keyboard, mut out) = keyboard(Gating::Held, Duration::ZERO);
    keyboard.keymap.instruments.clear();
    press(&mut keyboard, &mut out, Key::Char('a'));
    release(&mut keyboard, &mut out, Key::Char('a'));
    press(&mut keyboard, &mut out, Key::Backspace);
    assert!(drain(&mut out).is_empty());
}

const NOTES_OFF: Event = Event::AllNotesOff {
    instrument: INSTRUMENT,
};
const SOUND_OFF: Event = Event::AllSoundOff {
    instrument: INSTRUMENT,
};

// the first tap sends at once, so it is never held back to wait for a
// second; the second adds All Sound Off after the release
#[test]
fn a_double_tap_of_stop_cuts_the_sound() {
    let (mut keyboard, mut out) = keyboard(Gating::Held, Duration::ZERO);
    press(&mut keyboard, &mut out, Key::Char('a'));
    drain(&mut out);
    let start = Instant::now();

    keyboard.stop(start, &mut out);
    assert_eq!(drain(&mut out), vec![NOTES_OFF]);
    keyboard.stop(start + DOUBLETAP / 2, &mut out);
    assert_eq!(drain(&mut out), vec![NOTES_OFF, SOUND_OFF]);
    assert!(keyboard.held.is_empty());
}

#[test]
fn taps_of_stop_apart_only_release() {
    let (mut keyboard, mut out) = keyboard(Gating::Held, Duration::ZERO);
    let start = Instant::now();
    keyboard.stop(start, &mut out);
    keyboard.stop(start + DOUBLETAP, &mut out);
    assert_eq!(drain(&mut out), vec![NOTES_OFF, NOTES_OFF]);
}

#[test]
fn a_zero_doubletap_threshold_never_cuts_the_sound() {
    let (mut keyboard, mut out) = keyboard(Gating::Held, Duration::ZERO);
    keyboard.keymap.doubletap = Duration::ZERO;
    let start = Instant::now();
    keyboard.stop(start, &mut out);
    keyboard.stop(start, &mut out);
    assert_eq!(drain(&mut out), vec![NOTES_OFF, NOTES_OFF]);
}

#[test]
fn held_gating_ignores_autorepeat() {
    let (mut keyboard, mut out) = keyboard(Gating::Held, Duration::ZERO);
    for _ in 0..3 {
        press(&mut keyboard, &mut out, Key::Char('a'));
    }
    assert_eq!(ons(&mut out), vec![60]);
}

#[test]
fn held_gating_retriggers_after_release() {
    let (mut keyboard, mut out) = keyboard(Gating::Held, Duration::ZERO);
    press(&mut keyboard, &mut out, Key::Char('a'));
    release(&mut keyboard, &mut out, Key::Char('a'));
    press(&mut keyboard, &mut out, Key::Char('a'));
    assert_eq!(ons(&mut out), vec![60, 60]);
}

#[test]
fn held_gating_plays_and_releases_shifted_keys() {
    let (mut keyboard, mut out) = keyboard(Gating::Held, Duration::ZERO);
    press(&mut keyboard, &mut out, Key::Char('A'));
    press(&mut keyboard, &mut out, Key::Char('A'));
    release(&mut keyboard, &mut out, Key::Char('A'));
    assert_eq!(
        drain(&mut out),
        vec![
            Event::NoteOn {
                instrument: INSTRUMENT,
                note: 72,
                velocity: 100,
                root: None,
            },
            Event::NoteOff {
                instrument: INSTRUMENT,
                note: 72,
            },
        ]
    );
}

#[test]
fn fixed_gating_ignores_autorepeat() {
    let (mut keyboard, mut out) = keyboard(Gating::Fixed, Duration::ZERO);
    press(&mut keyboard, &mut out, Key::Char('a'));
    // the note ends before the first repeat, as with a short gate
    keyboard.tick(&mut out);
    press(&mut keyboard, &mut out, Key::Char('a'));
    assert_eq!(ons(&mut out), vec![60]);
}

#[test]
fn fixed_gating_window_follows_the_repeats() {
    let (mut keyboard, _out) = keyboard(Gating::Fixed, Duration::ZERO);
    let start = Instant::now();
    let step = REPEAT / 2;
    assert!(!keyboard.repeated('a', start));
    // each repeat restarts the window, so a long hold stays one note
    assert!(keyboard.repeated('a', start + step));
    assert!(keyboard.repeated('a', start + step * 2));
    assert!(keyboard.repeated('a', start + step * 3));
    // a press after a full window of quiet is a new keystroke
    assert!(!keyboard.repeated('a', start + step * 3 + REPEAT));
    // keys are timed separately
    assert!(!keyboard.repeated('s', start + step));
}

// the default threshold against GNOME's autorepeat, 500 ms then every
// 30: a held key sounds again at the delay and never after, while
// quarter notes at 120 bpm each sound
#[test]
fn fixed_gating_a_short_threshold_passes_fast_notes() {
    let (mut keyboard, _out) = keyboard(Gating::Fixed, Duration::ZERO);
    keyboard.keymap.autorepeat = Duration::from_millis(60);
    let ms = |n| Instant::now() + Duration::from_millis(n);

    let start = Instant::now();
    assert!(!keyboard.repeated('a', start));
    assert!(!keyboard.repeated('a', start + Duration::from_millis(500)));
    assert!(keyboard.repeated('a', start + Duration::from_millis(530)));
    assert!(keyboard.repeated('a', start + Duration::from_millis(560)));

    let beat = ms(10_000);
    for n in 0..4 {
        let at = beat + Duration::from_millis(500 * n);
        assert!(!keyboard.repeated('s', at), "quarter {n} sounds");
    }
}

#[test]
fn fixed_gating_zero_window_retriggers_every_press() {
    let (mut keyboard, mut out) = keyboard(Gating::Fixed, Duration::ZERO);
    keyboard.keymap.autorepeat = Duration::ZERO;
    press(&mut keyboard, &mut out, Key::Char('a'));
    press(&mut keyboard, &mut out, Key::Char('a'));
    assert_eq!(ons(&mut out), vec![60, 60]);
}

#[test]
fn a_ctrl_binding_needs_ctrl() {
    let (mut keyboard, mut out) = keyboard(Gating::Held, Duration::ZERO);
    let ctrl = Stroke {
        key: Key::Char('c'),
        kind: Kind::Press,
        ctrl: true,
    };
    assert_eq!(handled(&mut keyboard, ctrl, &mut out), Outcome::Quit);
    let plain = stroke(Key::Char('c'), Kind::Press);
    assert_eq!(handled(&mut keyboard, plain, &mut out), Outcome::Continue);
}

/// `j` moves down, `o` toggles the oscilloscope, and rows 1 and 3 have
/// keys, row 2's taken.
fn normal_keyboard() -> Keyboard {
    let (mut keyboard, _) = keyboard(Gating::Held, Duration::from_millis(200));
    keyboard.keymap.navigate.down = vec![Key::Char('j')];
    keyboard.keymap.navigate.oscilloscope = vec![Key::Char('o')];
    keyboard.keymap.navigate.rows = vec![Some(Key::Char('1')), None, Some(Key::Char('3'))];
    keyboard
}

#[test]
fn a_held_move_key_repeats_and_the_other_normal_keys_do_not() {
    let keyboard = normal_keyboard();
    let down = Some(Action::Move(Dir::Down));
    assert_eq!(keyboard.navigate(stroke(Key::Char('j'), Kind::Press)), down);
    assert_eq!(
        keyboard.navigate(stroke(Key::Char('j'), Kind::Repeat)),
        down
    );
    assert_eq!(
        keyboard.navigate(stroke(Key::Char('j'), Kind::Release)),
        None
    );
    assert_eq!(
        keyboard.navigate(stroke(Key::Char('o'), Kind::Repeat)),
        None
    );
    assert_eq!(
        keyboard.navigate(stroke(Key::Char('1'), Kind::Repeat)),
        None
    );
}

#[test]
fn a_row_after_a_taken_key_keeps_its_number() {
    let keyboard = normal_keyboard();
    let row = |ch| keyboard.navigate(stroke(Key::Char(ch), Kind::Press));
    assert_eq!(row('1'), Some(Action::Row(1)));
    assert_eq!(row('3'), Some(Action::Row(3)));
}

fn listed(held: &Held) -> Vec<(char, u8)> {
    held.notes[..held.len].to_vec()
}

#[test]
fn held_lists_the_newest_key_first() {
    let (mut keyboard, mut out) = keyboard(Gating::Held, Duration::ZERO);
    assert_eq!(keyboard.held(), Held::default());
    press(&mut keyboard, &mut out, Key::Char('a'));
    press(&mut keyboard, &mut out, Key::Char('s'));
    press(&mut keyboard, &mut out, Key::Char('A'));
    let held = keyboard.held();
    assert_eq!(listed(&held), [('A', 72), ('s', 62), ('a', 60)]);
    assert_eq!(held.total, 3);
    release(&mut keyboard, &mut out, Key::Char('s'));
    assert_eq!(listed(&keyboard.held()), [('A', 72), ('a', 60)]);
    release(&mut keyboard, &mut out, Key::Char('a'));
    press(&mut keyboard, &mut out, Key::Char('a'));
    assert_eq!(listed(&keyboard.held()), [('a', 60), ('A', 72)]);
    keyboard.panic(&mut out);
    assert_eq!(keyboard.held(), Held::default());
}

#[test]
fn fixed_notes_leave_held_when_their_gate_ends() {
    let (mut keyboard, mut out) = keyboard(Gating::Fixed, Duration::ZERO);
    press(&mut keyboard, &mut out, Key::Char('a'));
    assert_eq!(listed(&keyboard.held()), [('a', 60)]);
    keyboard.tick(&mut out);
    assert_eq!(keyboard.held().total, 0);
    assert_eq!(keyboard.gating(), Gating::Fixed);
}

#[test]
fn held_carries_at_most_its_array_and_counts_the_rest() {
    let notes: HashMap<char, u8> = ('a'..='z').zip(40..).collect();
    let (keyboard, _) = keyboard(Gating::Held, Duration::ZERO);
    let mut keymap = keyboard.keymap().clone();
    keymap.notes = notes;
    let mut keyboard = Keyboard::new(keymap, Gating::Held);
    let mut out = Vec::new();
    for ch in 'a'..='z' {
        press(&mut keyboard, &mut out, Key::Char(ch));
    }
    let held = keyboard.held();
    assert_eq!(held.len, HELD);
    assert_eq!(held.total, 26);
    assert_eq!(held.notes[0], ('z', 65));
}

#[test]
fn every_navigate_binding_is_what_its_key_does() {
    let (mut keyboard, _) = keyboard(Gating::Held, Duration::ZERO);
    let navigate = &mut keyboard.keymap.navigate;
    let fields = [
        &mut navigate.left,
        &mut navigate.down,
        &mut navigate.up,
        &mut navigate.right,
        &mut navigate.instrument,
        &mut navigate.oscilloscope,
        &mut navigate.spectrum,
        &mut navigate.peak,
        &mut navigate.peak_history,
        &mut navigate.tuner,
        &mut navigate.diagnostics,
        &mut navigate.verbosity,
        &mut navigate.zoom,
        &mut navigate.mute,
        &mut navigate.select,
        &mut navigate.next,
        &mut navigate.previous,
    ];
    for (field, key) in fields.into_iter().zip('A'..) {
        *field = vec![Key::Char(key)];
    }
    let table = bindings(&keyboard.keymap.navigate);
    assert_eq!(table.len(), 17);
    for (action, keys) in table {
        let press = keyboard.navigate(stroke(keys[0], Kind::Press));
        assert_eq!(press, Some(action), "{keys:?}");
        let repeat = keyboard.navigate(stroke(keys[0], Kind::Repeat));
        let moves = matches!(action, Action::Move(_));
        assert_eq!(repeat, moves.then_some(action), "{keys:?}");
    }
}
