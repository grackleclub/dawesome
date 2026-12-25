use super::*;
use crate::graph::{Monitor, Role, Streams, Topology};
use crate::input::keyboard::{bindings, Action};
use crate::spec::TuiConfig;

pub(crate) const DEFAULT_SCENE: &str = include_str!("../../../lua/stock/scene/default.lua");

const TWO_VOICES_ONE_KEYBOARD: &str = r"
local a, b = daw.instrument({}), daw.instrument({})
local keys = daw.input.keyboard({})
keys:connect(a)
keys:connect(b)
return daw.scene({ input = { keys } })
";

const ONE_VOICE_ONE_KEYBOARD: &str =
    include_str!("../../../tests/lua/cases/one_voice_one_keyboard.lua");

const TWO_VOICES_KEYBOARD_ON_FIRST: &str = r"
local a, b = daw.instrument({}), daw.instrument({})
local keys = daw.input.keyboard({})
keys:connect(a)
local pads = daw.input.midi({})
pads:connect(b)
return daw.scene({ input = { keys, pads } })
";

const MIDI_ONLY: &str = r"
local a = daw.instrument({})
local pads = daw.input.midi({ channel = 10 })
pads:connect(a)
return daw.scene({ input = { pads } })
";

/// The diagnostics pane shown at start, as most of these tests want.
pub(crate) fn tui() -> TuiConfig {
    let mut tui = crate::script::config_defaults().tui;
    tui.diagnostics_visible = true;
    tui
}

/// Output on stream 0 with two channels, audio input on 1, each
/// instrument's pool after.
fn launched_from(source: &str, audio_in: bool, gating: Gating, tui: &TuiConfig) -> Model {
    started(
        source,
        audio_in,
        gating,
        tui,
        Persisted::first(tui, Severity::Info),
    )
}

/// As a session opens `source`, with what `persisted` brings.
pub(crate) fn started(
    source: &str,
    audio_in: bool,
    gating: Gating,
    tui: &TuiConfig,
    persisted: Persisted,
) -> Model {
    let mut scene = crate::script::load_source(source, "test", 48000).unwrap();
    // a zero gate is due at the next tick
    scene.keymap.gate = Duration::ZERO;
    // long enough that presses sent back to back fall inside both
    scene.keymap.autorepeat = Duration::from_secs(1);
    scene.keymap.doubletap = Duration::from_secs(1);
    let pools = scene.reports.len();
    let streams = Streams {
        output: 0,
        input: audio_in.then_some(1),
        pools: (0..pools).map(|i| 2 + i).collect(),
    };
    let topology = Topology::new(&scene, audio_in, "test device", &streams);
    let mut model = Model::new(
        Keyboard::new(scene.keymap, gating),
        scene.freqs,
        scene.names,
        4,
        topology,
        Mutes::new(pools),
    );
    model.start(tui, &persisted);
    model
}

pub(crate) fn launched(source: &str) -> Model {
    launched_from(source, false, Gating::Held, &tui())
}

fn launched_fixed(source: &str) -> Model {
    launched_from(source, true, Gating::Fixed, &tui())
}

pub(crate) fn press(model: &mut Model, ch: char) -> Vec<Cmd> {
    send(model, key(ch, false))
}

pub(crate) fn press_key(model: &mut Model, key: Key) -> Vec<Cmd> {
    send(model, named(key))
}

fn tick_after_gate(model: &mut Model) -> Vec<Cmd> {
    send(model, Msg::Tick)
}

fn role(model: &Model) -> Role {
    model.topology.nodes[model.ui.node].role
}

/// The first key the model's keymap binds to `action`.
pub(crate) fn bound(model: &Model, action: Action) -> Key {
    bindings(&model.keyboard.keymap().navigate)
        .into_iter()
        .find(|&(bound, _)| bound == action)
        .and_then(|(_, keys)| keys.first().copied())
        .unwrap()
}

#[test]
fn launch_plays_the_keyboards_voice_or_else_focuses_the_output() {
    for (source, audio_in, expected) in [
        (DEFAULT_SCENE, false, (Mode::Instrument, Role::Keyboard)),
        (MIDI_ONLY, false, (Mode::Navigate, Role::Output)),
        (MIDI_ONLY, true, (Mode::Navigate, Role::Output)),
    ] {
        let model = launched_from(source, audio_in, Gating::Held, &tui());
        assert_eq!((model.ui.mode, role(&model)), expected);
    }
}

#[test]
fn launch_shows_the_monitors_settings_name_by_role() {
    let tui = tui();
    let model = launched_from(DEFAULT_SCENE, true, Gating::Held, &tui);
    for (i, node) in model.topology.nodes.iter().enumerate() {
        let expected = match node.role {
            Role::Instrument(_) => tui.monitor_show.voice,
            Role::AudioIn => tui.monitor_show.input,
            Role::Output => tui.monitor_show.out,
            _ => [false; Monitor::COUNT],
        };
        assert_eq!(model.shown.get(i), expected, "{}", node.label);
    }
}

#[test]
fn hjkl_play_in_instrument_and_move_in_normal() {
    let mut model = launched(TWO_VOICES_ONE_KEYBOARD);
    assert!(!press(&mut model, 'l').is_empty()); // a note
    press_key(&mut model, Key::Esc);
    assert_eq!(model.ui.mode, Mode::Navigate);
    let before = model.ui.node;
    assert!(press(&mut model, 'l').is_empty()); // no note
    assert_ne!(model.ui.node, before);
}

#[test]
fn an_unbound_key_in_normal_never_plays() {
    let mut model = launched(DEFAULT_SCENE);
    press_key(&mut model, Key::Esc);
    let before = model.ui.node;
    assert!(press(&mut model, 'a').is_empty());
    assert!(press(&mut model, '=').is_empty());
    assert!(model.keyboard.octave().1, "the octave never moved");
    assert_eq!(model.ui.node, before);
}

#[test]
fn leaving_instrument_releases_held_notes_once_in_fixed_gating() {
    let out = node_of(&launched_fixed(DEFAULT_SCENE), Role::Output);
    for msg in [
        named(Key::Down),
        Msg::Click(Target::Node(out), read()),
        Msg::Click(Target::Log, read()),
    ] {
        let mut model = launched_fixed(DEFAULT_SCENE);
        press(&mut model, 'a');
        let cmds = send(&mut model, msg);
        assert_eq!(model.ui.mode, Mode::Navigate, "{msg:?}");
        assert!(notes_off(&cmds), "{msg:?}");
        assert!(tick_after_gate(&mut model).is_empty(), "{msg:?}");
    }
}

#[test]
fn i_enters_instrument_on_a_connected_voice() {
    let mut model = launched(DEFAULT_SCENE);
    press_key(&mut model, Key::Esc);
    press(&mut model, 'i');
    assert_eq!(model.ui.mode, Mode::Instrument);
    assert_eq!(model.ui.notice, None);
}

#[test]
fn i_on_an_unconnected_voice_says_so() {
    let mut model = launched(TWO_VOICES_KEYBOARD_ON_FIRST);
    press_key(&mut model, Key::Esc);
    press(&mut model, '2');
    press(&mut model, 'i');
    assert_eq!(model.ui.mode, Mode::Navigate);
    assert!(model.ui.notice.is_some());
}

#[test]
fn i_off_a_voice_says_so() {
    let mut model = launched(MIDI_ONLY);
    press(&mut model, 'i');
    assert_eq!(model.ui.mode, Mode::Navigate);
    assert!(model.ui.notice.is_some());
}

const KEYBOARD_AND_AN_IDLE_PAD: &str = r"
local a = daw.instrument({})
local keys = daw.input.keyboard({})
keys:connect(a)
local pads = daw.input.midi({})
return daw.scene({ input = { keys, pads } })
";

/// `model` in NAVIGATE, focused on the first node of `role`.
fn on(model: &mut Model, role: Role) -> usize {
    press_key(model, Key::Esc);
    let node = model
        .topology
        .nodes
        .iter()
        .position(|node| node.role == role)
        .unwrap();
    model.ui.node = node;
    model.ui.focus = Focus::Node;
    node
}

#[test]
fn i_on_the_keyboard_plays_it() {
    let mut model = launched(TWO_VOICES_ONE_KEYBOARD);
    let keyboard = on(&mut model, Role::Keyboard);
    press(&mut model, 'i');
    assert_eq!(model.ui.node, keyboard);
    assert_eq!(model.ui.mode, Mode::Instrument);
    assert_eq!(model.ui.notice, None);
}

#[test]
fn i_on_a_voice_the_keyboard_plays_hands_focus_to_the_keyboard() {
    let mut model = launched(TWO_VOICES_ONE_KEYBOARD);
    let keyboard = node_of(&model, Role::Keyboard);
    on(&mut model, Role::Instrument(1));
    press(&mut model, 'i');
    assert_eq!((model.ui.node, model.ui.mode), (keyboard, Mode::Instrument));
    assert_eq!(model.ui.notice, None);
}

#[test]
fn a_click_on_the_keyboards_hint_plays_it() {
    let mut model = launched(TWO_VOICES_ONE_KEYBOARD);
    let keyboard = on(&mut model, Role::Keyboard);
    send(&mut model, Msg::Click(Target::Mode, read()));
    assert_eq!(model.ui.node, keyboard);
    assert_eq!(model.ui.mode, Mode::Instrument);
}

#[test]
fn i_on_a_pad_does_what_i_on_its_voice_would() {
    let mut model = launched(TWO_VOICES_KEYBOARD_ON_FIRST);
    let pad = on(&mut model, Role::Midi);
    press(&mut model, 'i');
    // the keyboard does not play the pad's voice
    assert_eq!(model.ui.node, pad);
    assert_eq!(model.ui.mode, Mode::Navigate);
    assert!(model.ui.notice.is_some());
}

#[test]
fn i_on_an_unconnected_input_changes_nothing() {
    let mut model = launched(KEYBOARD_AND_AN_IDLE_PAD);
    let pad = on(&mut model, Role::Midi);
    press(&mut model, 'i');
    assert_eq!(model.ui.node, pad);
    assert_eq!(model.ui.mode, Mode::Navigate);
    send(&mut model, Msg::Click(Target::Mode, read()));
    assert_eq!((model.ui.node, model.ui.mode), (pad, Mode::Navigate));
}

#[test]
fn a_digit_focuses_its_rows_voice() {
    let mut model = launched(TWO_VOICES_ONE_KEYBOARD);
    press_key(&mut model, Key::Esc);
    press(&mut model, '2');
    assert_eq!(role(&model), Role::Instrument(1));
    press(&mut model, '1');
    assert_eq!(role(&model), Role::Instrument(0));
    assert_eq!(model.ui.mode, Mode::Navigate);
}

#[test]
fn a_digit_past_the_last_row_does_nothing() {
    let mut model = launched(DEFAULT_SCENE);
    press_key(&mut model, Key::Esc);
    let before = model.ui.node;
    press(&mut model, '7');
    assert_eq!(model.ui.node, before);
}

#[test]
fn toggles_only_apply_to_tapped_nodes() {
    let mut model = launched(DEFAULT_SCENE);
    press_key(&mut model, Key::Esc);
    press(&mut model, 'h');
    assert_eq!(role(&model), Role::Keyboard);
    let shown = model.shown.get(model.ui.node);
    press(&mut model, 'o');
    assert_eq!(model.shown.get(model.ui.node), shown);
}

#[test]
fn a_toggle_flips_the_focused_nodes_monitor() {
    let mut model = launched(MIDI_ONLY);
    let scope = Monitor::Oscilloscope as usize;
    let was = model.shown.get(model.ui.node)[scope];
    press(&mut model, 'o');
    assert_eq!(model.shown.get(model.ui.node)[scope], !was);
}

#[test]
fn d_flips_the_diagnostics_pane() {
    let mut model = launched(MIDI_ONLY);
    let was = model.ui.diagnostics;
    press(&mut model, 'd');
    assert_eq!(model.ui.diagnostics, !was);
}

fn tapped(model: &Model) -> Vec<usize> {
    let nodes = &model.topology.nodes;
    (0..nodes.len())
        .filter(|&node| nodes[node].stream.is_some())
        .collect()
}

fn landings(model: &mut Model, key: Key, count: usize) -> Vec<usize> {
    (0..count)
        .map(|_| {
            press_key(model, key);
            model.ui.node
        })
        .collect()
}

#[test]
fn next_and_previous_step_through_tapped_nodes_and_wrap() {
    let mut model = launched(TWO_VOICES_ONE_KEYBOARD);
    press_key(&mut model, Key::Esc);
    let tapped = tapped(&model);
    let [a, b, out] = tapped[..] else {
        panic!("{tapped:?}");
    };
    assert_eq!(landings(&mut model, Key::Tab, 4), [a, b, out, a]);
    assert_eq!(landings(&mut model, Key::BackTab, 3), [out, b, a]);
}

#[test]
fn next_and_previous_skip_a_node_without_monitors() {
    let mut model = launched(TWO_VOICES_ONE_KEYBOARD);
    press_key(&mut model, Key::Esc);
    let [_, b, out] = tapped(&model)[..] else {
        panic!("three tapped nodes");
    };
    let sum = model
        .topology
        .nodes
        .iter()
        .position(|node| node.role == Role::Sum)
        .unwrap();
    assert!((b..out).contains(&sum));
    model.ui.node = sum;
    assert_eq!(landings(&mut model, Key::Tab, 1), [out]);
    model.ui.node = sum;
    assert_eq!(landings(&mut model, Key::BackTab, 1), [b]);
}

#[test]
fn tab_in_normal_moves_off_a_mono_voice_to_the_next_tapped_node() {
    let mut model = launched(DEFAULT_SCENE);
    on(&mut model, Role::Instrument(0));
    assert!(press_key(&mut model, Key::Tab).is_empty());
    assert_eq!(role(&model), Role::Output);
    assert_eq!(model.ui.mode, Mode::Navigate);
}

#[test]
fn tab_and_backtab_keep_a_zoom_on_the_node_they_land_on() {
    let mut model = launched(TWO_VOICES_ONE_KEYBOARD);
    let [a, b, _] = tapped(&model)[..] else {
        panic!("three tapped nodes");
    };
    on(&mut model, Role::Instrument(0));
    press(&mut model, 'z');
    assert_eq!(landings(&mut model, Key::Tab, 1), [b]);
    assert!(model.ui.zoomed);
    assert_eq!(landings(&mut model, Key::BackTab, 1), [a]);
    assert!(model.ui.zoomed);
}

#[test]
fn tab_on_the_only_tapped_node_takes_focus_back_from_the_log() {
    let mut model = launched(MIDI_ONLY);
    for node in &mut model.topology.nodes {
        if node.role != Role::Output {
            node.stream = None;
        }
    }
    let out = model.ui.node;
    model.ui.focus = Focus::Log;
    press_key(&mut model, Key::Tab);
    assert_eq!((model.ui.node, model.ui.focus), (out, Focus::Node));
}

#[test]
fn tab_in_instrument_neither_moves_focus_nor_leaves() {
    let mut model = launched(DEFAULT_SCENE);
    let before = model.ui.node;
    assert!(press_key(&mut model, Key::Tab).is_empty());
    assert!(press_key(&mut model, Key::BackTab).is_empty());
    assert_eq!((model.ui.mode, model.ui.node), (Mode::Instrument, before));
}

#[test]
fn tab_in_instrument_while_zoomed_turns_through_the_monitors() {
    let mut model = launched(TWO_VOICES_ONE_KEYBOARD);
    let keyboard = model.ui.node;
    let [a, b, out] = tapped(&model)[..] else {
        panic!("three tapped nodes");
    };
    click(&mut model, Target::Word(Action::Zoom));
    let shown = |model: &Model| crate::session::zoomed_on(&model.topology, &model.ui);
    assert_eq!(shown(&model), Some(a));
    for (key, want) in [
        (Key::Tab, b),
        (Key::Tab, out),
        (Key::Tab, a),
        (Key::BackTab, out),
    ] {
        assert!(press_key(&mut model, key).is_empty());
        assert_eq!(shown(&model), Some(want), "{key:?}");
        assert!(model.ui.zoomed);
        assert_eq!((model.ui.node, model.ui.mode), (keyboard, Mode::Instrument));
    }
    // a new zoom starts from the keyboard's voice again
    click(&mut model, Target::Word(Action::Zoom));
    click(&mut model, Target::Word(Action::Zoom));
    assert_eq!(shown(&model), Some(a));
}

#[test]
fn the_quit_prompt_clears_the_notice() {
    let mut model = launched(MIDI_ONLY);
    model.ui.overlay = Overlay::Asking;
    model.ui.notice = Some("left from before");
    press(&mut model, 'n');
    assert_eq!(model.ui.overlay, Overlay::None);
    assert_eq!(model.ui.notice, None);
}

fn click(model: &mut Model, target: Target) -> Vec<Cmd> {
    send(model, Msg::Click(target, read()))
}

pub(crate) fn node_of(model: &Model, role: Role) -> usize {
    model
        .topology
        .nodes
        .iter()
        .position(|n| n.role == role)
        .unwrap()
}

#[test]
fn a_click_on_a_voice_focuses_it_and_one_on_the_keyboard_plays() {
    let mut model = launched(TWO_VOICES_ONE_KEYBOARD);
    press_key(&mut model, Key::Esc);
    let second = model.grid.row(2).unwrap();
    assert!(click(&mut model, Target::Node(second)).is_empty());
    assert_eq!((model.ui.node, model.ui.mode), (second, Mode::Navigate));
    let keyboard = node_of(&model, Role::Keyboard);
    assert!(click(&mut model, Target::Node(keyboard)).is_empty());
    assert_eq!((model.ui.node, model.ui.mode), (keyboard, Mode::Instrument));
}

#[test]
fn a_click_under_an_overlay_leaves_the_graph_alone() {
    for overlay in [Overlay::Asking, Overlay::Help, Overlay::Menu] {
        let mut model = launched(TWO_VOICES_ONE_KEYBOARD);
        press_key(&mut model, Key::Esc);
        model.ui.overlay = overlay;
        let before = model.ui;
        let second = model.grid.row(2).unwrap();
        assert!(click(&mut model, Target::Node(second)).is_empty());
        // a click off the menu shuts it; the others stay
        let overlay_after = match overlay {
            Overlay::Menu => Overlay::None,
            other => other,
        };
        let want = Ui {
            overlay: overlay_after,
            ..before
        };
        assert_eq!(model.ui, want, "{overlay:?}");
    }
}

#[test]
fn a_click_on_the_played_voice_stays_in_instrument() {
    let mut model = launched(DEFAULT_SCENE);
    let voice = model.ui.node;
    assert!(click(&mut model, Target::Node(voice)).is_empty());
    assert_eq!((model.ui.node, model.ui.mode), (voice, Mode::Instrument));
}

#[test]
fn a_click_past_the_last_node_does_nothing() {
    let mut model = launched(DEFAULT_SCENE);
    let before = (model.ui.node, model.ui.mode);
    let past = model.topology.nodes.len();
    assert!(click(&mut model, Target::Node(past)).is_empty());
    assert_eq!((model.ui.node, model.ui.mode), before);
}

fn on_the_log() -> Model {
    let mut model = launched(DEFAULT_SCENE);
    assert!(model.ui.diagnostics);
    press_key(&mut model, Key::Esc);
    click(&mut model, Target::Log);
    assert_eq!(model.ui.focus, Focus::Log);
    model
}

#[test]
fn j_at_the_graphs_bottom_stays_in_the_graph() {
    let mut model = launched(DEFAULT_SCENE);
    // the MIDI input is the last line
    let last = on(&mut model, Role::Midi);
    press(&mut model, 'j');
    press_key(&mut model, Key::Down);
    assert_ne!(model.ui.focus, Focus::Log);
    assert_eq!((model.ui.node, model.ui.mode), (last, Mode::Navigate));
    assert_eq!(model.ui.scroll, Scroll::default());
}

#[test]
fn the_down_arrow_at_the_graphs_bottom_stays_in_instrument() {
    let mut model = launched(ONE_VOICE_ONE_KEYBOARD);
    let keyboard = model.ui.node;
    press_key(&mut model, Key::Down);
    assert_ne!(model.ui.focus, Focus::Log);
    assert_eq!((model.ui.node, model.ui.mode), (keyboard, Mode::Instrument));
}

#[test]
fn moves_go_through_the_graph_while_the_log_has_focus() {
    let mut model = on_the_log();
    press(&mut model, 'k');
    press(&mut model, 'j');
    assert_eq!(model.ui.scroll, Scroll::default());
    press(&mut model, 'h');
    assert_ne!(model.ui.focus, Focus::Log);
    assert_eq!(role(&model), Role::Keyboard);
}

#[test]
fn a_click_on_the_log_focuses_it_and_one_on_the_graph_returns() {
    let mut model = launched(DEFAULT_SCENE);
    let voice = model.ui.node;
    click(&mut model, Target::Log);
    assert_eq!(model.ui.focus, Focus::Log);
    assert_eq!((model.ui.node, model.ui.mode), (voice, Mode::Navigate));
    click(&mut model, Target::Graph);
    assert_ne!(model.ui.focus, Focus::Log);
    assert_eq!(model.ui.node, voice);
}

#[test]
fn a_click_on_a_node_returns_from_the_log_to_that_node() {
    let mut model = on_the_log();
    let out = node_of(&model, Role::Output);
    click(&mut model, Target::Node(out));
    assert_ne!(model.ui.focus, Focus::Log);
    assert_eq!(model.ui.node, out);
}

#[test]
fn a_click_on_a_hidden_log_does_nothing() {
    let mut model = launched(DEFAULT_SCENE);
    model.ui.diagnostics = false;
    assert!(click(&mut model, Target::Log).is_empty());
    assert_ne!(model.ui.focus, Focus::Log);
    assert_eq!(model.ui.mode, Mode::Instrument);
}

#[test]
fn d_hides_the_log_and_returns_focus_to_the_graph() {
    let mut model = on_the_log();
    let voice = model.ui.node;
    press(&mut model, 'd');
    assert!(!model.ui.diagnostics);
    assert_ne!(model.ui.focus, Focus::Log);
    assert_eq!(model.ui.node, voice);
}

#[test]
fn i_from_the_log_plays_the_focused_voice() {
    let mut model = on_the_log();
    press(&mut model, 'i');
    assert_eq!(model.ui.mode, Mode::Instrument);
    assert_ne!(model.ui.focus, Focus::Log);
}

#[test]
fn the_wheel_scrolls_the_log_under_it_whatever_has_focus() {
    for mut model in [launched(DEFAULT_SCENE), on_the_log()] {
        let before = (model.ui.node, model.ui.mode, model.ui.focus);
        assert!(send(&mut model, Msg::Scroll(Target::Log, 2)).is_empty());
        assert_eq!(model.ui.scroll.lines, 2);
        assert_eq!((model.ui.node, model.ui.mode, model.ui.focus), before);
    }
}

#[test]
fn the_wheel_off_the_log_changes_nothing() {
    for mut model in [launched(DEFAULT_SCENE), on_the_log()] {
        let before = model.glance();
        for over in [Target::Graph, Target::Node(0), Target::Blank] {
            assert!(send(&mut model, Msg::Scroll(over, 2)).is_empty());
            assert_eq!(model.glance(), before, "{over:?}");
        }
    }
}

#[test]
fn v_cycles_the_shown_level_in_normal() {
    let mut model = launched(DEFAULT_SCENE);
    assert_eq!(model.ui.verbosity, Severity::Info);
    assert!(!press(&mut model, 'v').is_empty());
    assert_eq!(model.ui.verbosity, Severity::Info);
    press_key(&mut model, Key::Esc);
    let seen: Vec<Severity> = (0..4)
        .map(|_| {
            press(&mut model, 'v');
            model.ui.verbosity
        })
        .collect();
    assert_eq!(
        seen,
        [
            Severity::Warn,
            Severity::Error,
            Severity::Debug,
            Severity::Info
        ]
    );
}

fn zoomed() -> Model {
    let mut model = launched(DEFAULT_SCENE);
    press_key(&mut model, Key::Esc);
    press(&mut model, 'z');
    assert!(model.ui.zoomed);
    model
}

const ZOOM: char = 'z';
const INSTRUMENT: char = 'i';

/// One voice under a keyboard whose zoom key is also a note.
fn zoom_key_plays() -> Model {
    let mut model = launched(ONE_VOICE_ONE_KEYBOARD);
    let mut keymap = model.keyboard.keymap().clone();
    keymap.notes.insert(ZOOM, 60);
    keymap.navigate = crate::spec::Navigate {
        zoom: vec![Key::Char(ZOOM)],
        instrument: vec![Key::Char(INSTRUMENT)],
        ..Default::default()
    };
    keymap.stop = vec![Key::Esc];
    model.keyboard = Keyboard::new(keymap, Gating::Held);
    model
}

fn note_on(cmds: &[Cmd]) -> bool {
    cmds.iter()
        .any(|c| matches!(c, Cmd::Play(Event::NoteOn { .. }, _)))
}

#[test]
fn z_in_instrument_plays_and_zooms_nothing() {
    let mut model = zoom_key_plays();
    assert_eq!(model.ui.mode, Mode::Instrument);
    assert!(note_on(&press(&mut model, ZOOM)));
    assert!(!model.ui.zoomed);
}

#[test]
fn z_plays_in_instrument_while_zoomed_and_unzooms_in_navigate_from_any_focus() {
    let zoomed = || {
        let mut model = zoom_key_plays();
        press_key(&mut model, Key::Esc);
        assert!(press(&mut model, ZOOM).is_empty());
        assert!(model.ui.zoomed);
        model
    };
    let mut model = zoomed();
    let voice = model.ui.node;
    press(&mut model, INSTRUMENT);
    assert_eq!(model.ui.mode, Mode::Instrument);
    assert_eq!(role(&model), Role::Keyboard);
    assert!(note_on(&press(&mut model, ZOOM)));
    assert!(model.ui.zoomed);
    let mut model = zoomed();
    click(&mut model, Target::Log);
    press(&mut model, ZOOM);
    assert!(!model.ui.zoomed);
    assert_eq!(model.ui.node, voice);
}

#[test]
fn escape_unzooms_and_still_counts_toward_the_double_tap() {
    let mut model = zoomed();
    let second = press_key(&mut model, Key::Esc);
    assert!(!model.ui.zoomed);
    assert!(sound_off(&second));
}

#[test]
fn a_move_while_zoomed_unzooms_first() {
    let mut model = zoomed();
    let voice = model.ui.node;
    press(&mut model, 'h');
    assert!(!model.ui.zoomed);
    assert_ne!(model.ui.node, voice);
}

fn sound_off(cmds: &[Cmd]) -> bool {
    cmds.iter()
        .any(|c| matches!(c, Cmd::Play(Event::AllSoundOff { .. }, _)))
}

fn notes_off(cmds: &[Cmd]) -> bool {
    cmds.iter()
        .any(|c| matches!(c, Cmd::Play(Event::AllNotesOff { .. }, _)))
}

#[test]
fn the_first_escape_leaves_instrument_and_releases_the_second_is_sound_off() {
    let mut model = launched(DEFAULT_SCENE);
    press(&mut model, 'a');
    let first = press_key(&mut model, Key::Esc);
    assert_eq!(model.ui.mode, Mode::Navigate);
    assert!(notes_off(&first) && !sound_off(&first));
    assert!(sound_off(&press_key(&mut model, Key::Esc)));
}

fn zoomed_on(role: Role) -> Model {
    let mut model = launched_from(DEFAULT_SCENE, true, Gating::Held, &tui());
    press_key(&mut model, Key::Esc);
    model.ui.node = model
        .topology
        .nodes
        .iter()
        .position(|node| node.role == role)
        .unwrap();
    press(&mut model, 'z');
    model
}

#[test]
fn zoom_flows_downstream_to_the_nearest_monitor_which_takes_focus() {
    for (from, to) in [
        (Role::Keyboard, Role::Instrument(0)),
        (Role::Midi, Role::Instrument(0)),
        (Role::Sum, Role::Output),
        (Role::Filter, Role::Output),
        (Role::Instrument(0), Role::Instrument(0)),
        (Role::AudioIn, Role::AudioIn),
        (Role::Output, Role::Output),
    ] {
        let model = zoomed_on(from);
        assert_eq!(model.ui.mode, Mode::Navigate, "{from:?}");
        assert!(model.ui.zoomed, "{from:?}");
        assert_eq!(role(&model), to, "{from:?}");
    }
}

#[test]
fn zoom_in_instrument_shows_the_voice_and_the_keyboard_keeps_focus() {
    let mut model = launched(DEFAULT_SCENE);
    let keyboard = model.ui.node;
    click(&mut model, Target::Word(Action::Zoom));
    assert!(model.ui.zoomed);
    assert_eq!((model.ui.node, model.ui.mode), (keyboard, Mode::Instrument));
    let voice = crate::session::monitor_of(&model.topology, keyboard).unwrap();
    assert_eq!(model.topology.nodes[voice].role, Role::Instrument(0));
}

/// A second press of `msg`'s key at once, as OS autorepeat sends it.
fn held(model: &mut Model, msg: Msg) {
    send(model, msg);
    send(model, msg);
}

#[test]
fn under_fixed_a_held_one_shot_key_acts_once() {
    let mut model = launched_fixed(DEFAULT_SCENE);
    press_key(&mut model, Key::Esc);
    assert_eq!(model.ui.mode, Mode::Navigate);
    held(&mut model, key('z', false));
    assert!(model.ui.zoomed);
    let node = model.ui.node;
    let before = model.shown.get(node);
    held(&mut model, key('o', false));
    assert_ne!(model.shown.get(node), before);
    held(&mut model, key('?', false));
    assert_eq!(model.ui.overlay, Overlay::Help);
    let mut model = launched_fixed(DEFAULT_SCENE);
    held(&mut model, key('q', true));
    assert_eq!(model.ui.overlay, Overlay::Asking);
}

#[test]
fn under_fixed_a_held_move_still_repeats() {
    let mut model = launched_fixed(DEFAULT_SCENE);
    press_key(&mut model, Key::Esc);
    let start = model.ui.node;
    send(&mut model, named(Key::Right));
    let one = model.ui.node;
    assert_ne!(one, start);
    send(&mut model, named(Key::Right));
    assert_ne!(model.ui.node, one);
}

#[test]
fn the_quit_prompt_ignores_a_repeat() {
    let mut model = launched(DEFAULT_SCENE);
    press_key(&mut model, Key::Esc);
    model.ui.overlay = Overlay::Asking;
    let node = model.ui.node;
    let repeat = Stroke {
        key: Key::Left,
        kind: Kind::Repeat,
        ctrl: false,
    };
    send(&mut model, Msg::Key(repeat, read()));
    assert_eq!((model.ui.overlay, model.ui.node), (Overlay::Asking, node));
}

#[test]
fn off_the_graph_the_monitor_keys_and_zoom_do_nothing() {
    for focus in [Focus::Scene, Focus::Log] {
        let mut model = launched(DEFAULT_SCENE);
        press_key(&mut model, Key::Esc);
        model.ui.focus = focus;
        let shown: Vec<_> = (0..model.topology.nodes.len())
            .map(|n| model.shown.get(n))
            .collect();
        for ch in ['o', 's', 'g', 't', 'z'] {
            press(&mut model, ch);
        }
        let after: Vec<_> = (0..model.topology.nodes.len())
            .map(|n| model.shown.get(n))
            .collect();
        assert_eq!((after, model.ui.zoomed), (shown, false), "{focus:?}");
    }
}

#[test]
fn home_and_end_reach_the_first_and_last_node_from_the_graph() {
    for mode in [Mode::Navigate, Mode::Instrument] {
        let mut model = launched(DEFAULT_SCENE);
        model.ui.mode = mode;
        let last = model.topology.nodes.len() - 1;
        press_key(&mut model, Key::End);
        assert_eq!((model.ui.node, model.ui.mode), (last, Mode::Navigate));
        press_key(&mut model, Key::Home);
        assert_eq!(model.ui.node, 0);
        assert_eq!(model.ui.scroll, Scroll::default());
    }
    // the focused log still jumps
    let mut model = launched(DEFAULT_SCENE);
    click(&mut model, Target::Log);
    let node = model.ui.node;
    press_key(&mut model, Key::Home);
    assert_eq!((model.ui.node, model.ui.scroll.jump), (node, Jump::Top));
}
