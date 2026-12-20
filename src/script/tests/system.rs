//! A tone system: its tables, note names, and spelling.

use super::*;

#[test]
fn note_names_count_midi_and_keep_the_letters_octave() {
    let notes: Vec<i64> = eval(
        "{ daw.note.C4, daw.note.D4, daw.note.Eb4, daw.note.Cb4, daw.note.Bs3, daw.note.Fss4 }",
    );
    assert_eq!(notes, [60, 62, 63, 59, 60, 67]);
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
