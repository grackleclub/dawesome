//! Chords, sequences in a chain, and what a note carries to the timeline.

use super::*;
use crate::spec::Event;

/// `expr` evaluated with `daw` and the stock files built in.
fn eval<T: mlua::FromLuaMulti>(expr: &str) -> T {
    let lua = mlua::Lua::new();
    lua_register(&lua, None, None).unwrap();
    lua.load(format!("local daw = require(\"daw\")\nreturn {expr}"))
        .eval()
        .unwrap_or_else(|error| panic!("{expr}: {error}"))
}

/// The notes of `chord`, an expression where `c` is C major, `d` D minor.
fn notes(chord: &str) -> Vec<i64> {
    eval(&format!(
        "(function() local c = daw.scale.ionian:on(60) local d = daw.scale.aeolian:on(62) \
         return ({chord}).notes end)()"
    ))
}

#[test]
fn a_numeral_is_the_triad_on_its_degree_by_case() {
    assert_eq!(notes("c.chord.I"), [60, 64, 67]);
    assert_eq!(notes("c.chord.V"), [67, 71, 74]);
    assert_eq!(notes("c.chord.ii"), [62, 65, 69]);
    assert_eq!(notes("c.chord.vii"), [71, 74, 78]);
    // C♯ is outside D minor, and that is normal
    assert_eq!(notes("d.chord.V"), [69, 73, 76]);
    assert_eq!(notes("d.chord.v"), [69, 72, 76]);
    assert_eq!(notes("d.chord.i"), [62, 65, 69]);
}

#[test]
fn over_a_chord_tone_inverts() {
    assert_eq!(notes("c.chord.I:over(1)"), [60, 64, 67]);
    assert_eq!(notes("c.chord.I:over(3)"), [64, 67, 72]);
    assert_eq!(notes("c.chord.I:over(5)"), [67, 72, 76]);
}

#[test]
fn over_reads_the_systems_inversions() {
    // a system whose inversions name the tones 1, 4, 8 puts the second
    // chord tone in the bass for 4, and knows no 3
    let on = |bass: u8| -> Result<Vec<i64>, mlua::Error> {
        let lua = mlua::Lua::new();
        lua_register(&lua, None, None).unwrap();
        lua.load(format!(
            "local daw = require(\"daw\")\n\
             local opts = {{}}\n\
             for field, value in pairs(daw.system.tone_12) do opts[field] = value end\n\
             opts.inversions = {{ {{ bass = 1 }}, {{ bass = 4 }}, {{ bass = 8 }} }}\n\
             local scale = daw.scale({{ system = daw.system(opts), tones = daw.scale.ionian.tones }})\n\
             return scale:on(60).chord.I:over({bass}).notes"
        ))
        .eval()
    };
    assert_eq!(on(4).unwrap(), [64, 67, 72]);
    assert_eq!(on(8).unwrap(), [67, 72, 76]);
    assert!(on(3).is_err());
}

#[test]
fn over_a_chord_puts_its_note_below_the_root() {
    // iv/5 in D minor: A under G B♭ D
    assert_eq!(notes("d.chord.iv:over(d:degree(5))"), [57, 67, 70, 74]);
    // an unbound degree resolves in the chord's own key
    assert_eq!(notes("d.chord.iv:over(daw.degree(5))"), [57, 67, 70, 74]);
}

#[test]
fn a_degree_is_a_one_tone_chord() {
    assert_eq!(notes("d:degree(3)"), [65]);
    assert_eq!(notes("daw.degree(3):resolve(c)"), [64]);
    assert_eq!(notes("daw.chord.V:over(3):resolve(d)"), [73, 76, 81]);
}

/// Each note-on's note and root, in timeline order. `lead` and the keys
/// `c` (C major) and `g` (G major) are in scope.
fn played(scene: &str) -> Vec<(u8, Option<u8>)> {
    let source = format!(
        "local lead = daw.instrument({{}})\n\
         local c = daw.scale.ionian:on(60)\n\
         local g = daw.scale.ionian:on(67)\n\
         {scene}"
    );
    let scene = load_source(&source, "test", 48000).unwrap();
    scene
        .timeline
        .events
        .iter()
        .filter_map(|(_, event)| match *event {
            Event::NoteOn { note, root, .. } => Some((note, root)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_sequence_key_plays_unbound_steps_and_roots_its_notes() {
    let notes = played(
        "return daw.scene({ play = { daw.sequence({ key = g, \
         steps = { lead:note(daw.chord.I), lead:note(50), lead:note(c.chord.I) } }) } })",
    );
    assert_eq!(
        notes,
        [
            (67, Some(67)),
            (71, Some(67)),
            (74, Some(67)),
            (50, Some(67)),
            // bound to C, so rooted on C
            (60, Some(60)),
            (64, Some(60)),
            (67, Some(60)),
        ]
    );
}

#[test]
fn a_note_in_no_key_leaves_its_root_to_the_scene() {
    let notes =
        played("return daw.scene({ play = { daw.sequence({ steps = { lead:note(50) } }) } })");
    assert_eq!(notes, [(50, None)]);
}

#[test]
fn the_scene_key_plays_what_no_sequence_key_did() {
    let notes = played(
        "return daw.scene({ key = g, play = { daw.sequence({ steps = { lead:note(daw.degree(2)) } }) } })",
    );
    assert_eq!(notes, [(69, Some(67))]);
}

#[test]
fn transpose_moves_a_sequence_and_its_unbound_steps_only() {
    let notes = played(
        "local verse = daw.sequence({ steps = { lead:note(daw.degree(1)), lead:note(c:degree(1)) } })\n\
         return daw.scene({ play = { daw.sequence({ key = c, chain = { verse, verse:transpose(2) } }) } })",
    );
    assert_eq!(
        notes,
        [
            (60, Some(60)),
            (60, Some(60)),
            // the unbound degree moved; the bound one did not
            (62, Some(62)),
            (60, Some(60)),
        ]
    );
}

#[test]
fn a_keyless_sequence_in_a_keyed_chain_moves_once() {
    let notes = played(
        "local verse = daw.sequence({ steps = { lead:note(daw.degree(1)) } })\n\
         local song = daw.sequence({ key = c, chain = { verse, { lead:note(daw.degree(1)) } } })\n\
         return daw.scene({ play = { song:transpose(2) } })",
    );
    assert_eq!(notes, [(62, Some(62)), (62, Some(62))]);
}

#[test]
fn transpose_moves_a_sequence_key() {
    let notes = played(
        "local verse = daw.sequence({ key = c, steps = { lead:note(daw.chord.V) } })\n\
         return daw.scene({ play = { verse:transpose(-5) } })",
    );
    // G major's V is D F♯ A
    assert_eq!(notes, [(62, Some(55)), (66, Some(55)), (69, Some(55))]);
}

#[test]
fn a_sequence_in_a_chain_keeps_its_own_key() {
    let notes = played(
        "local bridge = daw.sequence({ key = g, steps = { lead:note(daw.chord.I) } })\n\
         return daw.scene({ play = { daw.sequence({ key = c, chain = { { lead:note(daw.degree(1)) }, bridge } }) } })",
    );
    assert_eq!(
        notes,
        [
            (60, Some(60)),
            (67, Some(67)),
            (71, Some(67)),
            (74, Some(67))
        ]
    );
}

#[test]
fn a_transposed_instrument_bakes_its_transposition() {
    let source = "local lead = daw.instrument({})\n\
                  local clarinet = lead:transpose(-2)\n\
                  return daw.scene({ play = { daw.sequence({ steps = { lead:note(60), clarinet:note(60) } }) } })";
    let scene = load_source(source, "test", 48000).unwrap();
    let transposed: Vec<i8> = scene
        .timeline
        .instruments
        .iter()
        .map(|instrument| instrument.transpose())
        .collect();
    assert_eq!(transposed, [0, -2]);
    let twice = load_source(
        "local low = daw.instrument({}):transpose(-2):transpose(-12)\n\
         return daw.scene({ play = { daw.sequence({ steps = { low:note(60) } }) } })",
        "test",
        48000,
    )
    .unwrap();
    assert_eq!(twice.timeline.instruments[0].transpose(), -14);
}

#[test]
fn a_just_tuning_follows_each_note_root() {
    let scene = load_source(
        "return daw.scene({ tuning = daw.tuning.just_a440, key = daw.scale.ionian:on(62) })",
        "test",
        48000,
    )
    .unwrap();
    let hz = |note, root| f64::from(scene.freqs.hz_at(note, root).unwrap());
    // from D, A is a pure fifth: D4 = 440 / (3/2), F♯ its pure third
    assert!((hz(62, 62) - 440.0 / 1.5).abs() < 1e-3);
    assert!((hz(66, 62) - 440.0 / 1.5 * 1.25).abs() < 1e-3);
    // from C, F♯ is 45/32 above C4 = 264
    assert!((hz(66, 60) - 264.0 * 45.0 / 32.0).abs() < 1e-3);
    assert_eq!(hz(69, 60), 440.0);
    assert_eq!(hz(69, 62), 440.0);
    // a note in no key counts from the scene's tonic
    assert_eq!(scene.freqs.hz(66), scene.freqs.hz_at(66, 62));
}

#[test]
fn a_fixed_root_ignores_the_note_root() {
    let scene = load_source(
        "return daw.scene({ tuning = daw.tuning({ temperament = daw.temperament.just_12, \
         reference = { note = 69, hz = 440 }, root = 60 }) })",
        "test",
        48000,
    )
    .unwrap();
    assert_eq!(scene.freqs.hz_at(66, 62), scene.freqs.hz_at(66, 60));
}

#[test]
fn a_sequence_in_a_chain_keeps_its_own_division() {
    // 48000 Hz at 60 bpm: a sixteenth is 12000 samples, a quintuplet 9600
    let source = "local lead = daw.instrument({})\n\
                  local five = daw.sequence({ division = 5, steps = { lead:note(60), lead:note(62), lead:note(64), lead:note(65), lead:note(67, { duration = 1 }) } })\n\
                  return daw.scene({ bpm = 60, play = { daw.sequence({ division = 4, \
                  chain = { { lead:note(48), lead:note(50) }, five, { lead:note(52) } } }) } })";
    let scene = load_source(source, "test", 48000).unwrap();
    let ons: Vec<(u64, u8)> = scene
        .timeline
        .events
        .iter()
        .filter_map(|(at, event)| match *event {
            Event::NoteOn { note, .. } => Some((*at, note)),
            _ => None,
        })
        .collect();
    assert_eq!(
        ons,
        [
            (0, 48),
            (12_000, 50),
            (24_000, 60),
            (33_600, 62),
            (43_200, 64),
            (52_800, 65),
            (62_400, 67),
            (72_000, 52),
        ]
    );
    // a duration of 1 is one step of its own division
    let off_67 = scene
        .timeline
        .events
        .iter()
        .find_map(|(at, event)| match *event {
            Event::NoteOff { note: 67, .. } => Some(*at),
            _ => None,
        });
    assert_eq!(off_67, Some(72_000));
    assert_eq!(
        scene.timeline.total_samples,
        84_000 + scene.timeline.instruments[0].release().samples(48000.0) as u64
    );
}

#[test]
fn equal_temperament_bakes_one_row_and_just_one_per_root() {
    let rows = |tuning: &str| {
        let source = format!("return daw.scene({{ tuning = daw.tuning.{tuning} }})");
        load_source(&source, "test", 48000)
            .unwrap()
            .freqs
            .rows()
            .len()
    };
    assert_eq!(rows("equal_a440"), 1);
    assert_eq!(rows("just_a440"), 12);
}
