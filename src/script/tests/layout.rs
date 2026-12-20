use super::*;

/// A scene playing `input`, a Lua expression, from `daw.input.*`.
fn played(input: &str) -> Scene {
    let source = format!(
        r#"
        local d = daw.scale.dorian:on(daw.note.D4)
        local c = daw.scale.ionian:on(daw.note.C4)
        local input = {input}
        input:connect(daw.instrument({{}}))
        return daw.scene({{ input = {{ input }} }})
        "#
    );
    load_source(&source, "test", 48000).unwrap_or_else(|error| panic!("{input}: {error:#}"))
}

fn keys(scene: &Scene, chars: &str) -> Vec<Option<u8>> {
    chars
        .chars()
        .map(|ch| scene.keymap.notes.get(&ch).copied())
        .collect()
}

#[test]
fn qwerty_with_no_key_plays_as_before() {
    let scene = played("daw.input.keyboard({ layout = daw.keyboard.qwerty })");
    // fourths between rows, a semitone along each
    assert_eq!(keys(&scene, "asq1zA"), [69, 70, 74, 79, 64, 81].map(Some));
}

#[test]
fn a_keyboard_in_a_key_plays_its_degrees_from_the_anchor() {
    let scene = played("daw.input.keyboard({ layout = daw.keyboard.qwerty, key = d })");
    // D dorian: D E F G A B C; rows a 4th, three degrees, apart
    assert_eq!(
        keys(&scene, "asdfghjk"),
        [62, 64, 65, 67, 69, 71, 72, 74].map(Some)
    );
    assert_eq!(keys(&scene, "qz"), [Some(67), Some(57)]);
    assert_eq!(keys(&scene, "A"), [Some(74)], "shifted is an octave up");
}

/// A one-template grid with rows `rows`, anchored on its second row's
/// first key, played in `key` with `offset`.
fn grid(rows: &str, offset: &str, key: &str) -> Scene {
    played(&format!(
        r#"daw.input.keyboard({{
            key = {key},
            layout = daw.input.keyboard.grid({{
                note = 60,
                {offset}
                template = {{
                    anchor = "a",
                    rows = {rows},
                    shifted = (function() local out = {{}} for i, row in ipairs({rows}) do out[i] = row:upper() end return out end)(),
                    stop = {{ "escape" }}, scope = {{}}, scroll_up = {{}}, scroll_down = {{}},
                    page_up = {{}}, page_down = {{}}, scroll_top = {{}}, scroll_end = {{}},
                    quit = {{ "ctrl-q" }}, quit_now = {{}}, octave_up = {{}}, octave_down = {{}}, help = {{}},
                }},
            }}),
        }})"#
    ))
}

#[test]
fn a_row_is_an_octave_up_when_the_scale_fits_in_it() {
    let scene = grid(r#"{ "zxcvbnmq", "asdfghjw" }"#, "", "c");
    // 7 degrees fit in the 8-key row below, so its next row is an octave up
    assert_eq!(keys(&scene, "za"), [Some(48), Some(60)]);
}

#[test]
fn a_row_continues_where_a_short_row_ends() {
    let scene = grid(r#"{ "zxcv", "asdf" }"#, "", "nil");
    // chromatic, 12 tones, does not fit in 4 keys
    assert_eq!(keys(&scene, "zva"), [Some(56), Some(59), Some(60)]);
}

#[test]
fn offset_takes_degrees_or_tones() {
    let degrees = grid(r#"{ "zxcv", "asdf" }"#, "offset = 2,", "c");
    assert_eq!(keys(&degrees, "z"), [Some(57)], "two degrees below C is A");
    let tones = grid(r#"{ "zxcv", "asdf" }"#, "offset = daw.tones(7),", "c");
    assert_eq!(keys(&tones, "z"), [Some(53)], "a 5th below C is F");
    // 6 tones is no degree of major, so it rounds down to a 4th
    let rounded = grid(r#"{ "zxcv", "asdf" }"#, "offset = daw.tones(6),", "c");
    assert_eq!(keys(&rounded, "z"), [Some(55)]);
}

#[test]
fn midi_with_no_layout_plays_as_pressed_whatever_its_key() {
    for input in ["daw.input.midi()", "daw.input.midi({ key = d })"] {
        let scene = played(input);
        let notes = &scene.midi[0].notes;
        assert_eq!(*notes, crate::spec::MidiNotes::pressed(), "{input}");
    }
}

#[test]
fn white_keys_play_the_inputs_key() {
    let scene = played("daw.input.midi({ layout = daw.layout.white_keys, key = d })");
    let notes = &scene.midi[0].notes;
    let played: Vec<_> = [60, 62, 64, 65, 72, 59].map(|key| notes.note(key)).into();
    assert_eq!(played, [62, 64, 65, 67, 74, 60].map(Some));
    assert_eq!(notes.note(61), None, "black keys play nothing");
}

#[test]
fn an_inputs_key_roots_its_live_notes() {
    let keyed = played("daw.input.keyboard({ key = d })");
    assert_eq!(keyed.keymap.root, Some(62));
    assert_eq!(played("daw.input.keyboard({})").keymap.root, None);
    assert_eq!(played("daw.input.midi({ key = d })").midi[0].root, Some(62));
    assert_eq!(played("daw.input.midi()").midi[0].root, None);
}
