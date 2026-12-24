//! Keys: degrees, transposition, and note names.

use super::*;

#[test]
fn degrees_climb_past_the_scale() {
    let notes: Vec<i64> = eval(
        "(function() local d = daw.scale.dorian:on(daw.note.D4) return { d:degree(1).notes[1], d:degree(3).notes[1], d:degree(8).notes[1], d:degree(9).notes[1] } end)()",
    );
    assert_eq!(notes, [62, 65, 74, 76]);
}

#[test]
fn transpose_moves_the_tonic() {
    let tonic: i64 = eval("daw.scale.dorian:on(daw.note.D4):transpose(2).tonic");
    assert_eq!(tonic, 64);
}

/// Every name of a key's scale, from its tonic up.
fn named(key: &str) -> Vec<String> {
    eval(&format!(
        "(function() local k = {key} local out = {{}} for n = 1, #k.scale.tones do out[n] = (k:name(k:degree(n).notes[1])) end return out end)()"
    ))
}

#[test]
fn keys_spell_their_scales_one_letter_each() {
    let ionian = |tonic: u8| named(&format!("daw.scale.ionian:on({tonic})"));
    assert_eq!(ionian(62), ["D", "E", "F♯", "G", "A", "B", "C♯"]);
    assert_eq!(ionian(61), ["D♭", "E♭", "F", "G♭", "A♭", "B♭", "C"]);
    assert_eq!(ionian(66), ["F♯", "G♯", "A♯", "B", "C♯", "D♯", "E♯"]);
    assert_eq!(ionian(71), ["B", "C♯", "D♯", "E", "F♯", "G♯", "A♯"]);
    assert_eq!(
        named("daw.scale.lydian:on(60)"),
        ["C", "D", "E", "F♯", "G", "A", "B"]
    );
    assert_eq!(
        named("daw.scale.aeolian:on(65)"),
        ["F", "G", "A♭", "B♭", "C", "D♭", "E♭"]
    );
}

#[test]
fn a_tonic_is_spelled_by_its_keys_own_degrees() {
    assert_eq!(
        named("daw.scale.aeolian:on(61)"),
        ["C♯", "D♯", "E", "F♯", "G♯", "A", "B"]
    );
    assert_eq!(
        named("daw.scale.aeolian:on(68)"),
        ["G♯", "A♯", "B", "C♯", "D♯", "E", "F♯"]
    );
    // B major's letters, its parent's, from the 2nd: not D♭ dorian's 7 flats
    let parent = named("daw.scale.ionian:on(59)");
    let mut rotated = parent[1..].to_vec();
    rotated.push(parent[0].clone());
    assert_eq!(named("daw.scale.dorian:on(61)"), rotated);
    assert_eq!(rotated, ["C♯", "D♯", "E", "F♯", "G♯", "A♯", "B"]);
}

#[test]
fn names_gives_every_note_as_name_does() {
    let names: Vec<String> = eval("daw.scale.aeolian:on(61):names()");
    let each: Vec<String> = eval(
        "(function() local k = daw.scale.aeolian:on(61) local out = {} for n = 0, 127 do local name, octave = k:name(n) out[n + 1] = name .. octave end return out end)()",
    );
    assert_eq!(names.len(), 128);
    assert_eq!(names, each);
    assert_eq!(names[61], "C♯4");
}

#[test]
fn names_also_gives_each_notes_scale_degree() {
    let degrees: Vec<String> = eval("select(3, daw.scale.ionian:on(62):names())");
    assert_eq!(degrees.len(), 128);
    // D major: D is 1, F♯ is 3, and F, off the scale, is ♭3
    assert_eq!(degrees[62], "1");
    assert_eq!(degrees[66], "3");
    assert_eq!(degrees[65], "♭3");
    assert_eq!(degrees[74], "1");
}

#[test]
fn names_also_gives_each_without_its_octave() {
    let names: Vec<String> = eval("daw.scale.aeolian:on(61):names()");
    let letters: Vec<String> = eval("select(2, daw.scale.aeolian:on(61):names())");
    assert_eq!(letters.len(), 128);
    assert_eq!(letters[61], "C♯");
    for (name, letter) in names.iter().zip(&letters) {
        let octave = name.strip_prefix(letter.as_str()).unwrap();
        assert!(octave.parse::<i32>().is_ok(), "{name} {letter}");
    }
}

#[test]
fn spelled_overrides_the_tonic_letter() {
    assert_eq!(
        named("daw.scale.ionian:on(61, { spelled = daw.sharp })"),
        ["C♯", "D♯", "E♯", "F♯", "G♯", "A♯", "B♯"]
    );
    assert_eq!(
        named("daw.scale.ionian:on(66, { spelled = daw.flat })"),
        ["G♭", "A♭", "B♭", "C♭", "D♭", "E♭", "F"]
    );
    // a natural tonic has no other letter to take
    assert_eq!(
        named("daw.scale.ionian:on(62, { spelled = daw.flat })")[0],
        "D"
    );
}

#[test]
fn name_returns_the_letters_octave() {
    let (name, octave): (String, i64) =
        eval("daw.scale.ionian:on(66, { spelled = daw.flat }):name(59)");
    assert_eq!((name.as_str(), octave), ("C♭", 4));
}

#[test]
fn the_readout_names_notes_by_the_scenes_key() {
    let scene = load_source(
        "return daw.scene({ key = daw.scale.ionian:on(daw.note.Db4) })",
        "test",
        48000,
    )
    .unwrap();
    assert_eq!(scene.names.name(66), Some("G♭4"));
    assert_eq!(scene.names.name(60), Some("C4"));
}

#[test]
fn without_a_key_the_readout_takes_each_tones_first_spelling() {
    let scene = load_source("return daw.scene({})", "test", 48000).unwrap();
    let names: Vec<&str> = (60..72).filter_map(|note| scene.names.name(note)).collect();
    assert_eq!(
        names,
        ["C4", "D♭4", "D4", "E♭4", "E4", "F4", "G♭4", "G4", "A♭4", "A4", "B♭4", "B4"]
    );
    assert_eq!(scene.names.name(0), Some("C-1"));
    assert_eq!(scene.names.name(127), Some("G9"));
}
