use super::*;
use crate::script::keymap::binding;
use crate::spec::{Diagnostic, Keymap};

#[test]
fn the_anchor_key_lands_on_its_note() {
    let scene = with_keyboard("daw.input.keyboard({})").unwrap();
    let notes = &scene.keymap.notes;

    assert_eq!(notes.get(&'a'), Some(&69)); // concert A
    assert_eq!(notes.get(&'s'), Some(&70)); // chromatic along the row
    assert_eq!(notes.get(&'z'), Some(&64)); // one row down is a 4th below
    assert_eq!(notes.get(&'q'), Some(&74)); // one row up is a 4th above
    assert_eq!(notes.get(&'A'), Some(&81)); // shifted is an octave up
    assert_eq!(notes.get(&'!'), Some(&91)); // and works on the number row
}

#[test]
fn changing_offset_keeps_the_anchor_on_pitch() {
    // a mandolin layout: rows a 5th apart instead of a 4th
    let scene = load_source(
        &case("changing_offset_keeps_the_anchor_on_pitch"),
        "test",
        48000,
    )
    .unwrap();

    assert_eq!(scene.keymap.notes.get(&'a'), Some(&69), "anchor holds");
    assert_eq!(scene.keymap.notes.get(&'q'), Some(&76), "a 5th above");
}

/// Loads a scene with instruments `a` and `b`, playing `a` once, whose
/// keyboard keys is wired by `wiring`, a Lua statement.
fn wired(wiring: &str) -> Scene {
    let source = format!(
        r#"
        local a, b = daw.instrument({{}}), daw.instrument({{}})
        local keys = daw.input.keyboard({{}})
        {wiring}
        return daw.scene({{
            play = {{ daw.sequence({{ steps = {{ a:note(60) }} }}) }},
            input = {{ keys }},
        }})
        "#
    );
    load_source(&source, "test", 48000).unwrap()
}

#[test]
fn the_keyboard_plays_the_instrument_it_is_connected_to() {
    let scene = wired("keys:connect(b)");
    assert_eq!(
        scene.timeline.instruments.len(),
        2,
        "b is baked for the keys"
    );
    assert_eq!(scene.keymap.instruments, vec![1]);
    assert!(scene.clean());
}

#[test]
fn connecting_twice_layers_both() {
    assert_eq!(
        wired("keys:connect(b) keys:connect(a)").keymap.instruments,
        vec![1, 0]
    );
    assert_eq!(
        wired("keys:connect(a) keys:connect(a)").keymap.instruments,
        vec![0]
    );
}

#[test]
fn midi_inputs_keep_their_device_channel_and_connections() {
    use crate::spec::{Device, MidiInput};
    let source = case("midi_inputs_keep_their_device_channel_and_connections");
    let scene = load_source(&source, "test", 48000).unwrap();
    assert_eq!(scene.keymap.instruments, vec![0]);
    assert_eq!(
        scene.midi,
        vec![
            MidiInput {
                device: Device::Named("KeyStep".to_string()),
                channel: Some(2),
                instruments: vec![1],
                octave: 4,
            },
            MidiInput {
                device: Device::Auto,
                channel: Some(10),
                instruments: vec![0, 1],
                octave: 4,
            },
            MidiInput {
                device: Device::Auto,
                channel: None,
                instruments: vec![1],
                octave: 4,
            },
        ]
    );
    assert!(scene.clean());
}

#[test]
fn a_scene_with_no_input_plays_no_keys_but_keeps_its_controls() {
    let scene = one_instrument(10, 48000);
    assert!(scene.keymap.notes.is_empty());
    assert!(scene.keymap.instruments.is_empty());
    assert!(!scene.keymap.stop.is_empty());
    assert!(!scene.keymap.quit_now.is_empty());
}

#[test]
fn structure_records_an_instrument_only_the_keys_reach() {
    let scene = wired("keys:connect(b)");
    let found: Vec<(&str, &str)> = scene
        .structure
        .iter()
        .filter(|node| node.kind == "instrument" || node.kind == "keyboard")
        .map(|node| (node.path.as_str(), node.kind.as_str()))
        .collect();
    assert_eq!(
        found,
        vec![
            ("input[1]", "keyboard"),
            ("input[1].connected[1]", "instrument"),
            ("play[1].steps[1][1].instrument", "instrument"),
        ]
    );
}

#[test]
fn a_scene_can_write_its_own_notes() {
    let scene = with_keyboard(
        r#"daw.input.keyboard({ layout = {
            notes = { a = 60, ["é"] = 62 }, stop = { "escape" },
            page_up = {}, page_down = {},
            scroll_top = {}, scroll_end = {}, quit = { "ctrl-q" }, quit_now = {},
            octave_up = {}, octave_down = {}, help = {},
        } })"#,
    )
    .unwrap();

    assert_eq!(scene.keymap.notes.len(), 2);
    assert_eq!(scene.keymap.notes.get(&'a'), Some(&60));
    assert_eq!(scene.keymap.notes.get(&'é'), Some(&62));
    assert_eq!(scene.keymap.name, None, "unnamed notes read as custom");
}

#[test]
fn a_scene_with_no_play_has_no_sequences_or_events() {
    let scene = with_keyboard("daw.input.keyboard({})").unwrap();
    assert!(scene.timeline.instruments.is_empty());
    assert!(scene.timeline.events.is_empty());
    assert!(scene.sequences.is_empty());
}

#[test]
fn the_default_layout_is_named() {
    let scene = with_keyboard("daw.input.keyboard({})").unwrap();
    assert_eq!(scene.keymap.name.as_deref(), Some("qwerty"));
}

#[test]
fn the_grid_reads_keys_outside_ascii() {
    let source = case("the_grid_reads_keys_outside_ascii");
    let scene = load_source(&source, "test", 48000).unwrap();
    let notes = &scene.keymap.notes;

    assert_eq!(notes.get(&'ä'), Some(&59));
    assert_eq!(notes.get(&'ü'), Some(&61));
    assert_eq!(notes.get(&'Ö'), Some(&72));
}

#[test]
fn every_built_in_layout_loads_with_a4_on_its_anchor() {
    for (layout, anchor) in [
        ("qwerty", 'a'),
        ("qwertz", 'a'),
        ("azerty", 'q'),
        ("dvorak", 'a'),
        ("colemak", 'a'),
    ] {
        let scene = with_keyboard(&format!(
            "daw.input.keyboard({{ layout = daw.keyboard.{layout} }})"
        ))
        .unwrap_or_else(|error| panic!("{layout}: {error:#}"));
        let keymap = &scene.keymap;
        assert_eq!(keymap.name.as_deref(), Some(layout));
        assert_eq!(keymap.notes.get(&anchor), Some(&69), "{layout}");
    }
}

#[test]
fn a_position_plays_the_same_note_in_every_layout() {
    // the top row's fourth key: r on qwerty, p on dvorak, r on azerty
    for (layout, key) in [
        ("qwerty", 'r'),
        ("dvorak", 'p'),
        ("azerty", 'r'),
        ("colemak", 'p'),
    ] {
        let scene = with_keyboard(&format!(
            "daw.input.keyboard({{ layout = daw.keyboard.{layout} }})"
        ))
        .unwrap();
        assert_eq!(scene.keymap.notes.get(&key), Some(&77), "{layout}");
    }
}

#[test]
fn a_layout_brings_its_own_control_keys() {
    // qwerty's octave and help characters are notes on qwertz
    let scene = with_keyboard("daw.input.keyboard({ layout = daw.keyboard.qwertz })").unwrap();
    let keymap = &scene.keymap;

    assert!(keymap.notes.contains_key(&'='), "shift 0 plays");
    assert!(keymap.notes.contains_key(&'/'), "shift 7 plays");
    assert_eq!(keymap.octave_down, vec![Key::Char('ß'), Key::Char('?')]);
    assert_eq!(keymap.help, vec![Key::Char('-'), Key::Char('_')]);
}

#[test]
fn a_keyboard_control_replaces_the_layouts() {
    let keymap = load_source(
        &case("a_keyboard_control_replaces_the_layouts"),
        "test",
        48000,
    )
    .unwrap()
    .keymap;

    assert_eq!(keymap.octave_up, vec![Key::Char(']')]);
    assert_eq!(keymap.octave_down, vec![Key::Char('-'), Key::Char('_')]);
    assert_eq!(keymap.name.as_deref(), Some("qwerty"));
}

#[test]
fn the_keyboard_starts_at_the_settings_octave_by_default() {
    let keymap = with_keyboard("daw.input.keyboard({})").unwrap().keymap;
    let built_in = settings().defaults.keyboard;
    assert_eq!(
        (keymap.octave, keymap.octave_low, keymap.octave_high),
        (
            built_in.octave,
            built_in.octave_low as i32,
            built_in.octave_high as i32,
        )
    );
}

#[test]
fn octave_limits_are_set_separately() {
    let keymap =
        with_keyboard("daw.input.keyboard({ octave = 0, octave_low = 3, octave_high = 4 })")
            .unwrap()
            .keymap;
    assert_eq!(
        (keymap.octave, keymap.octave_low, keymap.octave_high),
        (0, 3, 4)
    );
}

#[test]
fn an_octave_out_of_bounds_is_named() {
    for (field, expected) in [
        (
            "octave = 11",
            r#"OutOfRange { value: 11.0, bound: "-10 to 10" }"#,
        ),
        (
            "octave_low = -1",
            r#"OutOfRange { value: -1.0, bound: "0 to 10" }"#,
        ),
        (
            "octave_high = 1.5",
            r#"WrongType { expected: "a whole number", .. }"#,
        ),
        (
            "octave_range = 4",
            r#"UnknownField { field: "octave_range", .. }"#,
        ),
    ] {
        let error = with_keyboard(&format!("daw.input.keyboard({{ {field} }})"))
            .err()
            .expect(field);
        let got = format!("{:?}", error.kind());
        assert!(matches_debug(&got, expected), "{field}: {got}");
    }
}

#[test]
fn a_note_outside_midi_is_named() {
    for (note, value) in [("128", 128.0), ("-1", -1.0), ("60.5", 60.5)] {
        let error = with_keyboard(&format!(
            "daw.input.keyboard({{ layout = {{
                notes = {{ a = {note} }}, stop = {{ 'escape' }},
                page_up = {{}}, page_down = {{}},
                scroll_top = {{}}, scroll_end = {{}}, quit = {{ 'ctrl-q' }}, quit_now = {{}},
                octave_up = {{}}, octave_down = {{}}, help = {{}},
            }} }})"
        ))
        .err()
        .expect("not a MIDI note");
        assert!(
            matches!(error.kind(), ErrorKind::NoteRange { key, value: got }
                if key == "a" && *got == value),
            "{:?}",
            error.kind()
        );
    }
}

/// What the scene warned about keys bound twice.
fn bound_twice(scene: &Scene) -> Vec<&DiagnosticKind> {
    scene
        .diagnostics
        .iter()
        .map(|d| &d.kind)
        .filter(|kind| matches!(kind, DiagnosticKind::KeyTaken { .. }))
        .collect()
}

fn taken(key: &str, written: &'static str, default: &'static str, left: &[&str]) -> DiagnosticKind {
    DiagnosticKind::KeyTaken {
        key: key.to_string(),
        written,
        default,
        left: left.iter().map(|key| key.to_string()).collect(),
    }
}

#[test]
fn a_binding_the_scene_writes_replaces_a_default_with_a_warning() {
    let scene = with_keyboard(r#"daw.input.keyboard({ octave_up = { "pageup" } })"#).unwrap();
    assert_eq!(
        bound_twice(&scene),
        [&taken("pageup", "octave_up", "page_up", &[])]
    );
    assert_eq!(scene.keymap.octave_up, [Key::PageUp]);
    assert!(scene.keymap.page_up.is_empty());
}

#[test]
fn a_default_that_loses_one_of_its_keys_keeps_the_rest() {
    let scene = with_keyboard(r#"daw.input.keyboard({ help = { "ctrl-d" } })"#).unwrap();
    assert_eq!(
        bound_twice(&scene),
        [&taken("ctrl-d", "help", "quit_now", &["ctrl-c"])]
    );
    assert_eq!(scene.keymap.quit_now, [Key::Ctrl('c')]);
}

#[test]
fn two_bindings_the_scene_writes_on_one_key_fail_to_load() {
    let Err(error) = with_keyboard(
        r#"daw.input.keyboard({ stop = { "escape", "enter" }, help = { "?", "enter" } })"#,
    ) else {
        panic!("loaded");
    };
    assert!(
        matches!(error.kind(), ErrorKind::KeyBoundTwice { key, first: "stop", second: "help" }
            if key == "enter"),
        "{:?}",
        error.kind()
    );
}

#[test]
fn the_defaults_bind_no_key_twice() {
    let scene = with_keyboard("daw.input.keyboard()").unwrap();
    assert_eq!(bound_twice(&scene), Vec::<&DiagnosticKind>::new());
    let scene = with_keyboard(r#"daw.input.keyboard({ octave_up = { "]" } })"#).unwrap();
    assert_eq!(bound_twice(&scene), Vec::<&DiagnosticKind>::new());
}

#[test]
fn every_built_in_layout_binds_the_control_keys() {
    for layout in ["qwerty", "qwertz", "azerty", "dvorak", "colemak"] {
        let scene = with_keyboard(&format!(
            "daw.input.keyboard({{ layout = daw.keyboard.{layout} }})"
        ))
        .unwrap();
        let keymap = &scene.keymap;
        let keys = |names: &[&str]| -> Vec<Key> {
            names.iter().map(|name| binding(name).unwrap()).collect()
        };
        assert_eq!(keymap.stop, keys(&["escape"]), "{layout}");
        assert_eq!(keymap.navigate.next, keys(&["tab"]), "{layout}");
        assert_eq!(keymap.navigate.previous, keys(&["backtab"]), "{layout}");
        assert_eq!(keymap.page_up, keys(&["pageup"]), "{layout}");
        assert_eq!(keymap.page_down, keys(&["pagedown"]), "{layout}");
        assert_eq!(keymap.scroll_top, keys(&["home"]), "{layout}");
        assert_eq!(keymap.scroll_end, keys(&["end"]), "{layout}");
        assert_eq!(keymap.quit, keys(&["ctrl-q"]), "{layout}");
        assert_eq!(keymap.quit_now, keys(&["ctrl-c", "ctrl-d"]), "{layout}");
        assert_eq!(
            bound_twice(&scene),
            Vec::<&DiagnosticKind>::new(),
            "{layout}"
        );
    }
}

#[test]
fn a_keyboard_rebinds_one_control_and_keeps_the_layouts_others() {
    let scene = with_keyboard(r#"daw.input.keyboard({ stop = { "`" } })"#).unwrap();
    assert_eq!(scene.keymap.stop, vec![Key::Char('`')]);
    assert_eq!(scene.keymap.quit, vec![binding("ctrl-q").unwrap()]);
}

#[test]
fn a_layout_missing_a_control_key_fails_to_load() {
    let controls = [
        ("page_up", "{}"),
        ("page_down", "{}"),
        ("scroll_top", "{}"),
        ("scroll_end", "{}"),
        ("stop", r#"{ "escape" }"#),
        ("quit", r#"{ "ctrl-q" }"#),
        ("quit_now", "{}"),
        ("octave_up", "{}"),
        ("octave_down", "{}"),
        ("help", "{}"),
    ];
    let without = |missing: &str| {
        let bound: String = controls
            .iter()
            .filter(|(name, _)| *name != missing)
            .map(|(name, keys)| format!("{name} = {keys}, "))
            .collect();
        with_keyboard(&format!(
            "daw.input.keyboard({{ layout = {{ notes = {{ a = 60 }}, {bound} }} }})"
        ))
    };
    assert!(without("").is_ok());
    for (name, _) in controls {
        let error = without(name).err().expect(name);
        assert!(
            matches!(error.kind(), ErrorKind::Convert { what: "keyboard layout", source }
                if source.to_string().contains(&format!("missing field `{name}`"))),
            "{:?}",
            error.kind()
        );
    }
}

fn load_layout_with_warnings(layout: &str) -> (Keymap, Vec<Diagnostic>) {
    let scene = with_keyboard(&format!(
        "daw.input.keyboard({{ layout = daw.keyboard.{layout} }})"
    ))
    .unwrap();
    (scene.keymap, scene.diagnostics)
}

fn load_layout(layout: &str) -> Keymap {
    load_layout_with_warnings(layout).0
}

fn load_keyboard_with_warnings(options: &str) -> (Keymap, Vec<Diagnostic>) {
    let scene = with_keyboard(&format!("daw.input.keyboard({{ {options} }})")).unwrap();
    (scene.keymap, scene.diagnostics)
}

#[test]
fn qwerty_has_normal_defaults() {
    let keymap = load_layout("qwerty");
    assert_eq!(keymap.navigate.left, [Key::Char('h'), Key::Left]);
    assert_eq!(keymap.navigate.verbosity, [Key::Char('v')]);
    assert_eq!(keymap.navigate.zoom, [Key::Char('z')]);
    assert_eq!(keymap.navigate.mute, [Key::Char('m')]);
    assert_eq!(keymap.navigate.diagnostics, [Key::Char('d')]);
    assert_eq!(keymap.navigate.oscilloscope, [Key::Char('o')]);
    assert_eq!(keymap.navigate.spectrum, [Key::Char('s')]);
    assert_eq!(keymap.navigate.instrument, [Key::Char('i')]);
    assert_eq!(keymap.navigate.select, [Key::Enter]);
    assert_eq!(keymap.navigate.next, [Key::Tab]);
    assert_eq!(keymap.navigate.previous, [Key::BackTab]);
    assert_eq!(keymap.navigate.rows.len(), 9);
    assert!(keymap.navigate.rows.iter().all(Option::is_some));
}

#[test]
fn a_normal_key_may_also_be_a_note_key() {
    // h, j, k and l are notes on qwerty
    let (_, warnings) = load_layout_with_warnings("qwerty");
    assert!(!warnings
        .iter()
        .any(|w| matches!(w.kind, DiagnosticKind::KeyTaken { .. })));
}

#[test]
fn two_normal_controls_on_one_key_warn() {
    let (keymap, warnings) =
        load_keyboard_with_warnings(r#"navigate = { oscilloscope = { "p" } }"#);
    assert!(warnings
        .iter()
        .any(|w| matches!(w.kind, DiagnosticKind::KeyTaken { .. })));
    assert!(
        keymap.navigate.oscilloscope.contains(&Key::Char('p'))
            ^ keymap.navigate.peak.contains(&Key::Char('p'))
    );
}

#[test]
fn a_navigate_key_on_next_warns_and_the_written_side_keeps_it() {
    let (keymap, warnings) = load_keyboard_with_warnings(r#"navigate = { left = { "tab" } }"#);
    assert!(warnings.iter().any(|w| matches!(
        w.kind,
        DiagnosticKind::KeyTaken {
            written: "navigate.left",
            default: "navigate.next",
            ..
        }
    )));
    assert_eq!(keymap.navigate.left, [Key::Tab]);
    assert!(keymap.navigate.next.is_empty());

    let (keymap, warnings) = load_keyboard_with_warnings(r#"navigate = { previous = { "left" } }"#);
    assert!(warnings.iter().any(|w| matches!(
        w.kind,
        DiagnosticKind::KeyTaken {
            written: "navigate.previous",
            default: "navigate.left",
            ..
        }
    )));
    assert_eq!(keymap.navigate.previous, [Key::Left]);
    assert_eq!(keymap.navigate.left, [Key::Char('h')]);
}

#[test]
fn next_on_a_control_key_warns_and_the_written_side_keeps_it() {
    let (keymap, warnings) = load_keyboard_with_warnings(r#"navigate = { next = { "pageup" } }"#);
    assert!(warnings.iter().any(|w| matches!(
        w.kind,
        DiagnosticKind::KeyTaken {
            written: "navigate.next",
            default: "page_up",
            ..
        }
    )));
    assert_eq!(keymap.navigate.next, [Key::PageUp]);
    assert!(keymap.page_up.is_empty());
}

#[test]
fn the_scope_control_is_gone() {
    let error = with_keyboard(r#"daw.input.keyboard({ scope = { "tab" } })"#)
        .err()
        .expect("scope is no option");
    assert!(
        matches!(error.kind(), ErrorKind::UnknownField { field, .. } if field == "scope"),
        "{:?}",
        error.kind()
    );
    for layout in [
        r#"{ notes = { a = 60 }, stop = { "escape" }, scope = { "tab" },
            page_up = {}, page_down = {}, scroll_top = {}, scroll_end = {},
            quit = { "ctrl-q" }, quit_now = {}, octave_up = {}, octave_down = {},
            help = {} }"#,
        r#"daw.input.keyboard.grid({ template = { name = "t", anchor = "a",
            rows = { "a" }, shifted = { "A" }, stop = { "escape" },
            scope = { "tab" }, page_up = {}, page_down = {}, scroll_top = {},
            scroll_end = {}, quit = { "ctrl-q" }, quit_now = {},
            octave_up = {}, octave_down = {}, help = {} } })"#,
    ] {
        let error = with_keyboard(&format!("daw.input.keyboard({{ layout = {layout} }})"))
            .err()
            .expect(layout);
        assert!(
            matches!(error.kind(), ErrorKind::Convert { source, .. }
                if source.to_string().contains("unknown field `scope`")),
            "{layout}: {:?}",
            error.kind()
        );
    }
}

#[test]
fn a_verbosity_key_on_another_normal_key_warns_and_the_written_side_keeps_it() {
    let (keymap, warnings) = load_keyboard_with_warnings(r#"navigate = { verbosity = { "d" } }"#);
    assert!(warnings.iter().any(|w| matches!(
        w.kind,
        DiagnosticKind::KeyTaken {
            written: "navigate.verbosity",
            default: "navigate.diagnostics",
            ..
        }
    )));
    assert_eq!(keymap.navigate.verbosity, [Key::Char('d')]);
    assert!(keymap.navigate.diagnostics.is_empty());
}

#[test]
fn a_zoom_key_on_another_normal_key_warns_and_the_written_side_keeps_it() {
    let (keymap, warnings) = load_keyboard_with_warnings(r#"navigate = { zoom = { "i" } }"#);
    assert!(warnings.iter().any(|w| matches!(
        w.kind,
        DiagnosticKind::KeyTaken {
            written: "navigate.zoom",
            default: "navigate.instrument",
            ..
        }
    )));
    assert_eq!(keymap.navigate.zoom, [Key::Char('i')]);
    assert!(keymap.navigate.instrument.is_empty());
}

#[test]
fn a_mute_key_on_another_normal_key_warns_and_the_written_side_keeps_it() {
    let (keymap, warnings) = load_keyboard_with_warnings(r#"navigate = { mute = { "z" } }"#);
    assert!(warnings.iter().any(|w| matches!(
        w.kind,
        DiagnosticKind::KeyTaken {
            written: "navigate.mute",
            default: "navigate.zoom",
            ..
        }
    )));
    assert_eq!(keymap.navigate.mute, [Key::Char('z')]);
    assert!(keymap.navigate.zoom.is_empty());
}

#[test]
fn a_layout_has_no_scene_key() {
    let error = with_keyboard(r#"daw.input.keyboard({ scene = { "ctrl-s" } })"#)
        .err()
        .expect("scene is no option");
    assert!(
        matches!(error.kind(), ErrorKind::UnknownField { field, .. } if field == "scene"),
        "{:?}",
        error.kind()
    );
    let (keymap, warnings) =
        load_keyboard_with_warnings(r#"navigate = { diagnostics = { "ctrl-s" } }"#);
    assert_eq!(keymap.navigate.diagnostics, [Key::Ctrl('s')]);
    assert!(!warnings
        .iter()
        .any(|w| matches!(w.kind, DiagnosticKind::KeyTaken { .. })));
}

#[test]
fn a_row_that_loses_its_key_keeps_its_number() {
    let (keymap, _) = load_keyboard_with_warnings(r#"navigate = { peak = { "5" } }"#);
    let rows = &keymap.navigate.rows;
    assert_eq!(rows.len(), 9);
    assert_eq!(rows[3], Some(Key::Char('4')));
    assert_eq!(rows[4], None);
    assert_eq!(rows[5], Some(Key::Char('6')));
}

#[test]
fn the_normal_debug_key_is_gone() {
    let error = with_keyboard(r#"daw.input.keyboard({ navigate = { debug = { "d" } } })"#)
        .err()
        .expect("navigate.debug is no key");
    assert!(
        matches!(error.kind(), ErrorKind::Convert { source, .. }
            if source.to_string().contains("unknown field `debug`")),
        "{:?}",
        error.kind()
    );
}

#[test]
fn every_shipped_layout_selects_with_enter_and_enters_instrument_with_i() {
    for layout in ["qwerty", "qwertz", "azerty", "dvorak", "colemak"] {
        let (keymap, warnings) = load_layout_with_warnings(layout);
        assert_eq!(keymap.navigate.select, [Key::Enter], "{layout}");
        assert_eq!(keymap.navigate.instrument, [Key::Char('i')], "{layout}");
        assert!(
            !warnings
                .iter()
                .any(|w| matches!(w.kind, DiagnosticKind::KeyTaken { .. })),
            "{layout}"
        );
    }
}

#[test]
fn a_select_key_on_another_navigate_key_warns_and_the_written_side_keeps_it() {
    let (keymap, warnings) = load_keyboard_with_warnings(r#"navigate = { select = { "z" } }"#);
    assert!(warnings.iter().any(|w| matches!(
        w.kind,
        DiagnosticKind::KeyTaken {
            written: "navigate.select",
            default: "navigate.zoom",
            ..
        }
    )));
    assert_eq!(keymap.navigate.select, [Key::Char('z')]);
    assert!(keymap.navigate.zoom.is_empty());
}

#[test]
fn a_navigate_key_on_a_page_key_warns() {
    let (keymap, warnings) = load_keyboard_with_warnings(r#"navigate = { left = { "pageup" } }"#);
    assert!(warnings.iter().any(|w| matches!(
        w.kind,
        DiagnosticKind::KeyTaken {
            written: "navigate.left",
            default: "page_up",
            ..
        }
    )));
    assert_eq!(keymap.navigate.left, [Key::PageUp]);
    assert!(keymap.page_up.is_empty());
}

#[test]
fn the_menu_keys_are_gone() {
    for old in ["menu_up", "menu_down", "menu_pick", "menu_close"] {
        let error = with_keyboard(&format!(r#"daw.input.keyboard({{ {old} = {{ "w" }} }})"#))
            .err()
            .expect(old);
        assert!(
            matches!(error.kind(), ErrorKind::UnknownField { field, .. } if field == old),
            "{old}: {:?}",
            error.kind()
        );
    }
}

#[test]
fn the_maximize_key_is_gone() {
    let error = with_keyboard(r#"daw.input.keyboard({ navigate = { maximize = { "m" } } })"#)
        .err()
        .expect("navigate.maximize is no key");
    assert!(
        matches!(error.kind(), ErrorKind::Convert { source, .. }
            if source.to_string().contains("unknown field `maximize`")),
        "{:?}",
        error.kind()
    );
}

#[test]
fn the_old_monitor_keys_are_gone() {
    for old in ["scope", "spectrograph", "gain"] {
        let error = with_keyboard(&format!(
            r#"daw.input.keyboard({{ navigate = {{ {old} = {{ "o" }} }} }})"#
        ))
        .err()
        .expect(old);
        assert!(
            matches!(error.kind(), ErrorKind::Convert { source, .. }
                if source.to_string().contains(&format!("unknown field `{old}`"))),
            "{old}: {:?}",
            error.kind()
        );
    }
}

#[test]
fn the_normal_table_is_gone() {
    let error = with_keyboard(r#"daw.input.keyboard({ normal = { left = { "h" } } })"#)
        .err()
        .expect("normal is no option");
    assert!(
        matches!(error.kind(), ErrorKind::UnknownField { field, .. } if field == "normal"),
        "{:?}",
        error.kind()
    );
}

/// The scene's one MIDI input, built from `midi`, a `daw.input.midi` call.
fn midi_input(midi: &str) -> Result<crate::spec::MidiInput, crate::script::Error> {
    let source = format!(
        "local a = daw.instrument({{}}) local m = {midi} m:connect(a) \
         return daw.scene({{ input = {{ m }} }})"
    );
    load_source(&source, "test", 48000).map(|scene| scene.midi[0].clone())
}

#[test]
fn a_midi_input_takes_octave_4_unless_set() {
    assert_eq!(midi_input("daw.input.midi()").unwrap().octave, 4);
    assert_eq!(
        midi_input("daw.input.midi({ octave = 2 })").unwrap().octave,
        2
    );
}

#[test]
fn octave_bounds() {
    for octave in [-1, 7] {
        let midi = format!("daw.input.midi({{ octave = {octave} }})");
        assert_eq!(midi_input(&midi).unwrap().octave, octave);
    }
    for (octave, value) in [("-2", -2.0), ("8", 8.0)] {
        let midi = format!("daw.input.midi({{ octave = {octave} }})");
        let error = midi_input(&midi).expect_err(octave);
        assert!(
            matches!(error.kind(), ErrorKind::OutOfRange { value: got, .. } if *got == value),
            "{octave}: {:?}",
            error.kind()
        );
    }
    let error = midi_input("daw.input.midi({ octave = 2.5 })")
        .err()
        .unwrap();
    assert!(
        matches!(error.kind(), ErrorKind::WrongType { .. }),
        "{:?}",
        error.kind()
    );
}
