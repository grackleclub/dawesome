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
    // fourths between rows, a tone along each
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
                    scene = {{}}, menu_up = {{}}, menu_down = {{}}, menu_pick = {{}}, menu_close = {{}},
                    quit = {{ "ctrl-q" }}, quit_now = {{}}, octave_up = {{}}, octave_down = {{}}, help = {{}},
                }},
            }}),
        }})"#
    ))
}

#[test]
fn offset_is_tones_rounded_down_to_a_degree_in_a_key() {
    let rows = r#"{ "zxcv", "asdf" }"#;
    let fourths = grid(rows, "", "nil");
    assert_eq!(
        keys(&fourths, "za"),
        [Some(55), Some(60)],
        "5 tones as pressed"
    );
    let fifths = grid(rows, "offset = 7,", "c");
    assert_eq!(keys(&fifths, "z"), [Some(53)], "a 5th below C is F");
    // 6 tones is no degree of major, so it rounds down to a 4th
    let tritone = grid(rows, "offset = 6,", "c");
    assert_eq!(keys(&tritone, "z"), [Some(55)]);
}

#[test]
fn rows_start_on_the_scale_note_offset_tones_above_the_row_below() {
    let scene = played("daw.input.keyboard({ layout = daw.keyboard.qwerty, key = c })");
    // C major in fourths: G, C, F, then A, as 10 tones above C is no
    // note of the scale and rounds down; a fixed 3 degrees would be B
    assert_eq!(keys(&scene, "zaq1"), [55, 60, 65, 69].map(Some));
}

#[test]
fn a_keyboards_key_is_checked_whatever_its_layout() {
    for input in [
        "daw.input.keyboard({ layout = { name = \"bare\" }, key = 62 })",
        "daw.input.keyboard({ layout = { name = \"bare\" }, key = daw.scale.dorian })",
    ] {
        let source = format!("local input = {input}\nreturn daw.scene({{ input = {{ input }} }})");
        let error = load_source(&source, "test", 48000).err().expect(input);
        assert!(
            matches!(
                error.kind(),
                ErrorKind::Fault {
                    fault: super::fault::LuaFault::InputKey,
                    ..
                }
            ),
            "{input}: {error:#}"
        );
    }
}

#[test]
fn a_midi_input_takes_no_key() {
    let source = "local d = daw.scale.dorian:on(daw.note.D4)\n\
        return daw.scene({ input = { daw.input.midi({ key = d }) } })";
    let error = load_source(source, "test", 48000).err().expect("fails");
    let expected = ["device", "channel", "layout"];
    assert!(
        matches!(
            error.kind(),
            ErrorKind::UnknownField { field, expected: listed }
                if field == "key" && *listed == expected
        ),
        "{error:#}"
    );
}
