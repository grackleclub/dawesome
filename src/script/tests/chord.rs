//! Chords: numerals, inversions, and slash chords.

use super::*;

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
