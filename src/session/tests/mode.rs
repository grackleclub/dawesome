use super::*;
use crate::spec::TuiConfig;
use crate::tree::{Monitor, Role, Streams, Topology};

pub(crate) const DEFAULT_SCENE: &str = include_str!("../../../lua/stock/scene/default.lua");

const TWO_VOICES_ONE_KEYBOARD: &str = r"
local a, b = daw.instrument({}), daw.instrument({})
local keys = daw.input.keyboard({})
keys:connect(a)
keys:connect(b)
return daw.scene({ input = { keys } })
";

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

/// The settings' defaults, but with the diagnostics pane shown at start,
/// as most of these tests want its log there.
pub(crate) fn tui() -> TuiConfig {
    let mut tui = crate::script::config_defaults().tui;
    tui.diagnostics_visible = true;
    tui
}

/// `source` launched as a session would: the output is stream 0 with two
/// channels, the audio input stream 1, and each instrument's pool after.
fn launched_from(source: &str, audio_in: bool, gating: Gating, tui: &TuiConfig) -> Model {
    started(
        source,
        audio_in,
        gating,
        tui,
        Carried::first(tui, Severity::Info),
    )
}

/// `source` as a session opens it: its tree, keys and monitors built
/// afresh, with what `carried` brings from the session before.
pub(crate) fn started(
    source: &str,
    audio_in: bool,
    gating: Gating,
    tui: &TuiConfig,
    carried: Carried,
) -> Model {
    let mut scene = crate::script::load_source(source, "test", 48000).unwrap();
    // a zero gate is due at the next tick
    scene.keymap.gate = Duration::ZERO;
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
    );
    model.start(tui, &carried);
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

#[test]
fn launch_plays_the_keyboards_instrument() {
    let model = launched(DEFAULT_SCENE);
    assert_eq!(model.ui.mode, Mode::Instrument);
    assert_eq!(model.topology.nodes[model.ui.node].label, "morph");
}

#[test]
fn a_midi_only_scene_launches_in_normal_on_out() {
    let model = launched(MIDI_ONLY);
    assert_eq!(model.ui.mode, Mode::Navigate);
    assert_eq!(role(&model), Role::Output);
}

#[test]
fn without_a_keyboard_launch_focuses_the_output_even_with_an_input() {
    let model = launched_from(MIDI_ONLY, true, Gating::Held, &tui());
    assert_eq!(
        (model.ui.mode, role(&model)),
        (Mode::Navigate, Role::Output)
    );
}

#[test]
fn launch_leaves_the_log_without_focus() {
    let mut model = launched(MIDI_ONLY);
    assert_ne!(model.ui.focus, Focus::Log);
    // a line key; page keys scroll a shown log from anywhere
    press_key(&mut model, Key::Up);
    assert_eq!(model.ui.scroll.lines, 0);
}

#[test]
fn launch_shows_the_monitors_settings_name_by_role() {
    let tui = tui();
    let model = launched_from(DEFAULT_SCENE, true, Gating::Held, &tui);
    for (i, node) in model.topology.nodes.iter().enumerate() {
        let expected = match node.role {
            Role::Instrument(_) => tui.monitor_show.voice,
            Role::Through => tui.monitor_show.through,
            Role::Output => tui.monitor_show.out,
            _ => [false; 4],
        };
        assert_eq!(model.published.get(i), expected, "{}", node.label);
    }
    assert_eq!(model.ui.diagnostics, tui.diagnostics_visible);
}

#[test]
fn hjkl_play_in_instrument_and_move_in_normal() {
    let mut model = launched(TWO_VOICES_ONE_KEYBOARD);
    assert!(!press(&mut model, 'j').is_empty()); // a note
    press_key(&mut model, Key::Esc);
    assert_eq!(model.ui.mode, Mode::Navigate);
    let before = model.ui.node;
    assert!(press(&mut model, 'j').is_empty()); // no note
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
fn an_arrow_leaves_instrument_and_releases_held_notes_in_fixed_gating() {
    let mut model = launched_fixed(DEFAULT_SCENE);
    press(&mut model, 'a');
    let cmds = press_key(&mut model, Key::Down);
    assert_eq!(model.ui.mode, Mode::Navigate);
    assert!(cmds
        .iter()
        .any(|c| matches!(c, Cmd::Play(Event::AllNotesOff { .. }, _))));
    assert!(tick_after_gate(&mut model).is_empty()); // nothing ends twice
}

#[test]
fn a_second_escape_in_normal_is_all_sound_off() {
    let mut model = launched(DEFAULT_SCENE);
    press_key(&mut model, Key::Esc);
    let cmds = press_key(&mut model, Key::Esc);
    assert!(cmds
        .iter()
        .any(|c| matches!(c, Cmd::Play(Event::AllSoundOff { .. }, _))));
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
    assert_eq!(model.glance().ui.notice, model.ui.notice);
}

#[test]
fn i_off_a_voice_says_so() {
    let mut model = launched(MIDI_ONLY);
    press(&mut model, 'i');
    assert_eq!(model.ui.mode, Mode::Navigate);
    assert!(model.ui.notice.is_some());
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
    let shown = model.published.get(model.ui.node);
    press(&mut model, 'o');
    assert_eq!(model.published.get(model.ui.node), shown);
}

#[test]
fn a_toggle_flips_the_focused_nodes_monitor() {
    let mut model = launched(MIDI_ONLY);
    let scope = Monitor::Oscilloscope as usize;
    let was = model.published.get(model.ui.node)[scope];
    press(&mut model, 'o');
    assert_eq!(model.published.get(model.ui.node)[scope], !was);
}

#[test]
fn d_flips_the_debug_pane() {
    let mut model = launched(MIDI_ONLY);
    let was = model.ui.diagnostics;
    press(&mut model, 'd');
    assert_eq!(model.glance().ui.diagnostics, !was);
}

/// Every tapped node, in node order.
fn tapped(model: &Model) -> Vec<usize> {
    let nodes = &model.topology.nodes;
    (0..nodes.len())
        .filter(|&node| nodes[node].stream.is_some())
        .collect()
}

/// Where focus lands after each of `count` presses of `key`.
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
    assert_eq!(model.ui.node, a);
    assert_eq!(landings(&mut model, Key::Tab, 3), [b, out, a]);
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
    press_key(&mut model, Key::Esc);
    assert!(press_key(&mut model, Key::Tab).is_empty());
    assert_eq!(role(&model), Role::Output);
    assert_eq!(model.ui.mode, Mode::Navigate);
}

#[test]
fn tab_off_a_zoomed_node_unzooms_it() {
    let mut model = launched(TWO_VOICES_ONE_KEYBOARD);
    press_key(&mut model, Key::Esc);
    model.ui.zoomed = true;
    press_key(&mut model, Key::Tab);
    assert!(!model.ui.zoomed);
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
fn the_glance_shows_mode_and_focus() {
    let mut model = launched(DEFAULT_SCENE);
    let before = model.glance();
    assert_eq!(
        (before.ui.mode, before.ui.node),
        (model.ui.mode, model.ui.node)
    );
    press_key(&mut model, Key::Esc);
    assert_eq!(model.glance().ui.mode, Mode::Navigate);
}

#[test]
fn the_quit_prompt_clears_the_notice() {
    let mut model = launched(MIDI_ONLY);
    model.ui.asking = true;
    model.ui.notice = Some("left from before");
    press(&mut model, 'n');
    assert!(!model.ui.asking);
    assert_eq!(model.ui.notice, None);
}

fn click(model: &mut Model, target: Target) -> Vec<Cmd> {
    send(model, Msg::Click(target, read()))
}

fn node_of(model: &Model, role: Role) -> usize {
    model
        .topology
        .nodes
        .iter()
        .position(|n| n.role == role)
        .unwrap()
}

#[test]
fn a_click_on_a_voice_focuses_and_plays_it() {
    let mut model = launched(TWO_VOICES_ONE_KEYBOARD);
    press_key(&mut model, Key::Esc);
    let second = model.grid.row_voice(2).unwrap();
    assert!(click(&mut model, Target::Node(second)).is_empty());
    assert_eq!((model.ui.node, model.ui.mode), (second, Mode::Instrument));
    assert_eq!(model.glance().ui.node, second);
}

#[test]
fn a_click_leaves_instrument_and_releases_held_notes() {
    let mut model = launched_fixed(DEFAULT_SCENE);
    press(&mut model, 'a');
    let out = node_of(&model, Role::Output);
    let cmds = click(&mut model, Target::Node(out));
    assert_eq!((model.ui.node, model.ui.mode), (out, Mode::Navigate));
    assert!(cmds
        .iter()
        .any(|c| matches!(c, Cmd::Play(Event::AllNotesOff { .. }, _))));
    assert!(tick_after_gate(&mut model).is_empty()); // nothing ends twice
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

/// `DEFAULT_SCENE` in `NAVIGATE` with the log focused by a click.
fn on_the_log() -> Model {
    let mut model = launched(DEFAULT_SCENE);
    assert!(model.ui.diagnostics);
    press_key(&mut model, Key::Esc);
    click(&mut model, Target::Log);
    assert_eq!(model.ui.focus, Focus::Log);
    model
}

#[test]
fn j_at_the_trees_bottom_stays_in_the_tree() {
    let mut model = launched(DEFAULT_SCENE);
    press_key(&mut model, Key::Esc);
    let voice = model.ui.node;
    press(&mut model, 'j');
    press_key(&mut model, Key::Down);
    assert_ne!(model.ui.focus, Focus::Log);
    assert_eq!((model.ui.node, model.ui.mode), (voice, Mode::Navigate));
    assert_eq!(model.ui.scroll, Scroll::default());
}

#[test]
fn the_down_arrow_at_the_trees_bottom_stays_in_instrument() {
    let mut model = launched(DEFAULT_SCENE);
    let voice = model.ui.node;
    press_key(&mut model, Key::Down);
    assert_ne!(model.ui.focus, Focus::Log);
    assert_eq!((model.ui.node, model.ui.mode), (voice, Mode::Instrument));
}

#[test]
fn moves_go_through_the_tree_while_the_log_has_focus() {
    let mut model = on_the_log();
    press(&mut model, 'k');
    press(&mut model, 'j');
    assert_eq!(model.ui.scroll, Scroll::default());
    press(&mut model, 'h');
    assert_ne!(model.ui.focus, Focus::Log);
    assert_eq!(role(&model), Role::Keyboard);
}

#[test]
fn a_click_on_the_log_focuses_it_and_one_on_the_tree_returns() {
    let mut model = launched(DEFAULT_SCENE);
    let voice = model.ui.node;
    click(&mut model, Target::Log);
    assert_eq!(model.ui.focus, Focus::Log);
    assert_eq!((model.ui.node, model.ui.mode), (voice, Mode::Navigate));
    click(&mut model, Target::Tree);
    assert_ne!(model.ui.focus, Focus::Log);
    assert_eq!(model.ui.node, voice);
}

#[test]
fn a_click_on_the_log_leaves_instrument_and_releases_held_notes() {
    let mut model = launched_fixed(DEFAULT_SCENE);
    press(&mut model, 'a');
    let cmds = click(&mut model, Target::Log);
    assert_eq!(model.ui.focus, Focus::Log);
    assert_eq!(model.ui.mode, Mode::Navigate);
    assert!(cmds
        .iter()
        .any(|c| matches!(c, Cmd::Play(Event::AllNotesOff { .. }, _))));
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
fn d_hides_the_log_and_returns_focus_to_the_tree() {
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
fn the_wheel_scrolls_only_while_the_log_has_focus() {
    let mut model = launched(DEFAULT_SCENE);
    assert!(send(&mut model, Msg::Scroll(2)).is_empty());
    assert_eq!(model.ui.scroll, Scroll::default());
    let mut model = on_the_log();
    let before = (model.ui.node, model.ui.mode);
    send(&mut model, Msg::Scroll(2));
    assert_eq!(model.ui.scroll.lines, 2);
    assert_eq!(
        (model.ui.node, model.ui.mode, model.ui.focus),
        (before.0, before.1, Focus::Log)
    );
}

#[test]
fn v_cycles_the_shown_level_in_normal() {
    let mut model = launched(DEFAULT_SCENE);
    assert_eq!(model.glance().ui.verbosity, Severity::Info);
    // a note in INSTRUMENT
    assert!(!press(&mut model, 'v').is_empty());
    assert_eq!(model.ui.verbosity, Severity::Info);
    press_key(&mut model, Key::Esc);
    let seen: Vec<Severity> = (0..4)
        .map(|_| {
            press(&mut model, 'v');
            model.glance().ui.verbosity
        })
        .collect();
    assert_eq!(
        seen,
        [
            Severity::Debug,
            Severity::Error,
            Severity::Warn,
            Severity::Info
        ]
    );
}

/// `DEFAULT_SCENE` in `NAVIGATE` with its voice zoomed.
fn zoomed() -> Model {
    let mut model = launched(DEFAULT_SCENE);
    press_key(&mut model, Key::Esc);
    press(&mut model, 'z');
    assert!(model.glance().ui.zoomed);
    model
}

#[test]
fn z_in_instrument_plays_and_zooms_nothing() {
    let mut model = launched(DEFAULT_SCENE);
    assert!(!press(&mut model, 'z').is_empty());
    assert!(!model.ui.zoomed);
}

#[test]
fn z_unzooms_from_any_mode_and_focus() {
    let mut model = zoomed();
    let voice = model.ui.node;
    press(&mut model, 'i');
    assert_eq!(model.ui.mode, Mode::Instrument);
    assert!(press(&mut model, 'z').is_empty());
    assert!(!model.ui.zoomed);
    let mut model = zoomed();
    click(&mut model, Target::Log);
    press(&mut model, 'z');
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

/// `DEFAULT_SCENE` with audio in, in `NAVIGATE` on the node of `role`, after
/// a press of zoom.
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
fn zoom_does_nothing_on_a_node_without_a_tap() {
    for role in [
        Role::Keyboard,
        Role::Midi,
        Role::Mic,
        Role::Sum,
        Role::Filter,
    ] {
        let model = zoomed_on(role);
        assert_eq!(model.ui.mode, Mode::Navigate, "{role:?}");
        assert!(!model.glance().ui.zoomed, "{role:?}");
    }
}

#[test]
fn a_voice_the_input_and_out_still_zoom() {
    for role in [Role::Instrument(0), Role::Through, Role::Output] {
        assert!(zoomed_on(role).glance().ui.zoomed, "{role:?}");
    }
}
