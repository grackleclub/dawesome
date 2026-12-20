use super::*;

/// `expr` evaluated with `daw` and the stock files built in.
fn eval<T: mlua::FromLuaMulti>(expr: &str) -> T {
    let lua = mlua::Lua::new();
    lua_register(&lua, None, None).unwrap();
    lua.load(format!("local daw = require(\"daw\")\nreturn {expr}"))
        .eval()
        .unwrap_or_else(|error| panic!("{expr}: {error}"))
}

fn tones(scale: &str) -> Vec<i64> {
    eval(&format!("daw.scale.{scale}.tones"))
}

#[test]
fn modes_rotate_ionian() {
    assert_eq!(tones("ionian"), [0, 2, 4, 5, 7, 9, 11]);
    assert_eq!(tones("dorian"), [0, 2, 3, 5, 7, 9, 10]);
    assert_eq!(tones("phrygian"), [0, 1, 3, 5, 7, 8, 10]);
    assert_eq!(tones("lydian"), [0, 2, 4, 6, 7, 9, 11]);
    assert_eq!(tones("mixolydian"), [0, 2, 4, 5, 7, 9, 10]);
    assert_eq!(tones("aeolian"), [0, 2, 3, 5, 7, 8, 10]);
    assert_eq!(tones("locrian"), [0, 1, 3, 5, 6, 8, 10]);
    assert_eq!(tones("chromatic"), (0..12).collect::<Vec<_>>());
}

#[test]
fn a_mode_remembers_its_parent_and_degree() {
    let (same, degree, nickname): (bool, i64, String) = eval(
        "rawequal(daw.scale.dorian.parent, daw.scale.ionian), daw.scale.dorian.degree, daw.scale.dorian.nickname",
    );
    assert!(same);
    assert_eq!(degree, 2);
    assert_eq!(nickname, "halo");
}

#[test]
fn note_names_count_midi_and_keep_the_letters_octave() {
    let notes: Vec<i64> = eval(
        "{ daw.note.C4, daw.note.D4, daw.note.Eb4, daw.note.Cb4, daw.note.Bs3, daw.note.Fss4 }",
    );
    assert_eq!(notes, [60, 62, 63, 59, 60, 67]);
}

#[test]
fn degrees_climb_past_the_scale() {
    let notes: Vec<i64> = eval(
        "(function() local d = daw.scale.dorian:on(daw.note.D4) return { d:degree(1), d:degree(3), d:degree(8), d:degree(9) } end)()",
    );
    assert_eq!(notes, [62, 65, 74, 76]);
}

#[test]
fn transpose_moves_the_tonic() {
    let tonic: i64 = eval("daw.scale.dorian:on(daw.note.D4):transpose(2).tonic");
    assert_eq!(tonic, 64);
}

#[test]
fn tone_12_names_its_intervals_and_letters() {
    let rows: Vec<String> = eval(
        "(function() local out = {} for i, v in ipairs(daw.system.tone_12.intervals) do \
         out[i] = v.name .. '|' .. table.concat(v.degrees, ' ') .. '|' .. (v.extension or '') end return out end)()",
    );
    assert_eq!(
        rows,
        [
            "root|1|",
            "minor second|♭2 ♯1|♭9",
            "major second|2|9",
            "minor third|♭3 ♯2|♯9",
            "major third|3 ♭4|",
            "perfect fourth|4|11",
            "tritone|♭5 ♯4|♯11",
            "perfect fifth|5|",
            "minor sixth|♭6 ♯5|♭13",
            "major sixth|6 𝄫7|13",
            "minor seventh|♭7 ♯6|",
            "major seventh|7|",
            "octave|8|",
        ]
    );
    let letters: Vec<String> = eval("daw.system.tone_12.letters");
    assert_eq!(
        letters,
        ["C", "", "D", "", "E", "F", "", "G", "", "A", "", "B"]
    );
}

#[test]
fn tone_12_keys_its_accidentals_by_name() {
    let marks: Vec<String> = eval(
        "(function() local a = daw.system.tone_12.accidentals local out = {} \
         for i, name in ipairs({ 'sharp', 'double_sharp', 'flat', 'double_flat' }) do \
         out[i] = a[name].offset .. ' ' .. a[name].char .. ' ' .. a[name].ascii end return out end)()",
    );
    assert_eq!(marks, ["1 ♯ s", "2 𝄪 ss", "-1 ♭ b", "-2 𝄫 bb"]);
    let notes: Vec<i64> = eval(
        "{ daw.note.C4, daw.note.Eb4, daw.note.Cb4, daw.note.Bs3, daw.note.Fss4, daw.note.Dbb4 }",
    );
    assert_eq!(notes, [60, 63, 59, 60, 67, 60]);
}

#[test]
fn spell_follows_the_alphabet_rule() {
    let spelled: Vec<String> = eval(
        "{ daw.scale.ionian:on(62):spell(66), daw.scale.lydian:on(60):spell(66), daw.scale.locrian:on(60):spell(66), daw.scale.ionian:on(60):spell(61) }",
    );
    assert_eq!(spelled, ["3", "♯4", "♭5", "♭2"]);
}

/// Every name of a key's scale, from its tonic up.
fn named(key: &str) -> Vec<String> {
    eval(&format!(
        "(function() local k = {key} local out = {{}} for n = 1, #k.scale.tones do out[n] = (k:name(k:degree(n))) end return out end)()"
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
