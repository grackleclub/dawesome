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

fn tui() -> TuiConfig {
    crate::script::config_defaults().tui
}

/// `source` launched as a session would: the output is stream 0 with two
/// channels, the audio input stream 1, and each instrument's pool after.
fn launched_from(source: &str, audio_in: bool, gating: Gating, tui: &TuiConfig) -> Model {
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
    let channels = [2, usize::from(audio_in)]
        .into_iter()
        .chain(std::iter::repeat_n(1, pools))
        .collect();
    let scope = Selection {
        stream: 0,
        pick: Pick::Mix,
    };
    let mut model = Model::new(
        Keyboard::new(scene.keymap, gating),
        scene.freqs,
        scene.names,
        scope,
        channels,
        4,
        topology,
    );
    model.launch(tui);
    model
}

pub(crate) fn launched(source: &str) -> Model {
    launched_from(source, false, Gating::Held, &tui())
}

fn launched_fixed(source: &str) -> Model {
    launched_from(source, true, Gating::Fixed, &tui())
}

fn press(model: &mut Model, ch: char) -> Vec<Cmd> {
    send(model, key(ch, false))
}

fn press_key(model: &mut Model, key: Key) -> Vec<Cmd> {
    send(model, named(key))
}

fn tick_after_gate(model: &mut Model) -> Vec<Cmd> {
    send(model, Msg::Tick)
}

fn role(model: &Model) -> Role {
    model.topology.nodes[model.focus].role
}

#[test]
fn launch_plays_the_keyboards_instrument() {
    let model = launched(DEFAULT_SCENE);
    assert_eq!(model.mode, Mode::Instrument);
    assert_eq!(model.topology.nodes[model.focus].label, "morph");
}

#[test]
fn a_midi_only_scene_launches_in_normal_on_out() {
    let model = launched(MIDI_ONLY);
    assert_eq!(model.mode, Mode::Normal);
    assert_eq!(role(&model), Role::Output);
}

#[test]
fn launch_on_input_audio_focuses_through_or_falls_back_to_out() {
    let mut tui = tui();
    tui.source_stream = StreamName::InputAudio;
    tui.source_channel = 1;
    let model = launched_from(MIDI_ONLY, true, Gating::Held, &tui);
    assert_eq!(role(&model), Role::Through);
    assert_eq!(
        model.scope,
        Selection {
            stream: 1,
            pick: Pick::Channel(0)
        }
    );
    let model = launched_from(MIDI_ONLY, false, Gating::Held, &tui);
    assert_eq!(role(&model), Role::Output);
}

#[test]
fn launch_leaves_the_log_without_focus() {
    let mut model = launched(MIDI_ONLY);
    assert!(!model.on_log);
    // a line key; page keys scroll a shown log from anywhere
    press_key(&mut model, Key::Up);
    assert_eq!(model.scroll.lines, 0);
}

#[test]
fn launch_shows_the_monitors_settings_name_by_role() {
    let tui = tui();
    let model = launched_from(DEFAULT_SCENE, true, Gating::Held, &tui);
    for (node, shown) in model.topology.nodes.iter().zip(&model.shown) {
        let expected = match node.role {
            Role::Instrument(_) => tui.monitor_show.voice,
            Role::Through => tui.monitor_show.through,
            Role::Output => tui.monitor_show.out,
            _ => [false; 4],
        };
        assert_eq!(*shown, expected, "{}", node.label);
    }
    assert_eq!(model.debug, tui.debug_visible);
}

#[test]
fn hjkl_play_in_instrument_and_move_in_normal() {
    let mut model = launched(TWO_VOICES_ONE_KEYBOARD);
    assert!(!press(&mut model, 'j').is_empty()); // a note
    press_key(&mut model, Key::Esc);
    assert_eq!(model.mode, Mode::Normal);
    let before = model.focus;
    assert!(press(&mut model, 'j').is_empty()); // no note
    assert_ne!(model.focus, before);
}

#[test]
fn an_unbound_key_in_normal_never_plays() {
    let mut model = launched(DEFAULT_SCENE);
    press_key(&mut model, Key::Esc);
    let before = model.focus;
    assert!(press(&mut model, 'a').is_empty());
    assert!(press(&mut model, '=').is_empty());
    assert!(model.keyboard.octave().1, "the octave never moved");
    assert_eq!(model.focus, before);
}

#[test]
fn an_arrow_leaves_instrument_and_releases_held_notes_in_fixed_gating() {
    let mut model = launched_fixed(DEFAULT_SCENE);
    press(&mut model, 'a');
    let cmds = press_key(&mut model, Key::Down);
    assert_eq!(model.mode, Mode::Normal);
    assert!(cmds
        .iter()
        .any(|c| matches!(c, Cmd::Play(Event::AllNotesOff { .. }, _))));
    assert!(tick_after_gate(&mut model).is_empty()); // nothing ends twice
}

#[test]
fn an_arrow_with_nowhere_to_go_stays_in_instrument() {
    let mut model = launched(DEFAULT_SCENE);
    let before = model.focus;
    assert!(press_key(&mut model, Key::Up).is_empty());
    assert_eq!((model.mode, model.focus), (Mode::Instrument, before));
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
    assert_eq!(model.mode, Mode::Instrument);
    assert_eq!(model.notice, None);
}

#[test]
fn i_on_an_unconnected_voice_says_so() {
    let mut model = launched(TWO_VOICES_KEYBOARD_ON_FIRST);
    press_key(&mut model, Key::Esc);
    press(&mut model, '2');
    press(&mut model, 'i');
    assert_eq!(model.mode, Mode::Normal);
    assert!(model.notice.is_some());
    assert_eq!(model.glance().notice, model.notice);
}

#[test]
fn i_off_a_voice_says_so() {
    let mut model = launched(MIDI_ONLY);
    press(&mut model, 'i');
    assert_eq!(model.mode, Mode::Normal);
    assert!(model.notice.is_some());
}

#[test]
fn a_digit_focuses_its_rows_voice() {
    let mut model = launched(TWO_VOICES_ONE_KEYBOARD);
    press_key(&mut model, Key::Esc);
    press(&mut model, '2');
    assert_eq!(role(&model), Role::Instrument(1));
    press(&mut model, '1');
    assert_eq!(role(&model), Role::Instrument(0));
    assert_eq!(model.mode, Mode::Normal);
}

#[test]
fn a_digit_past_the_last_row_does_nothing() {
    let mut model = launched(DEFAULT_SCENE);
    press_key(&mut model, Key::Esc);
    let before = model.focus;
    press(&mut model, '7');
    assert_eq!(model.focus, before);
}

#[test]
fn toggles_only_apply_to_tapped_nodes() {
    let mut model = launched(DEFAULT_SCENE);
    press_key(&mut model, Key::Esc);
    press(&mut model, 'h');
    assert_eq!(role(&model), Role::Keyboard);
    let (shown, epoch) = (model.shown.clone(), model.glance().shown_epoch);
    press(&mut model, 'o');
    assert_eq!(model.shown, shown);
    assert_eq!(model.glance().shown_epoch, epoch);
}

#[test]
fn a_toggle_flips_the_focused_nodes_monitor() {
    let mut model = launched(MIDI_ONLY);
    let scope = Monitor::Scope as usize;
    let was = model.shown[model.focus][scope];
    let epoch = model.glance().shown_epoch;
    press(&mut model, 'o');
    assert_eq!(model.shown[model.focus][scope], !was);
    assert_ne!(model.glance().shown_epoch, epoch);
}

#[test]
fn a_view_reads_the_monitors_the_model_shows() {
    let mut model = launched(DEFAULT_SCENE);
    let mut published = Vec::new();
    model.published.read(&mut published);
    assert_eq!(published, model.shown);
    press_key(&mut model, Key::Esc);
    press(&mut model, 's');
    model.published.read(&mut published);
    assert_eq!(published, model.shown);
}

#[test]
fn d_flips_the_debug_pane() {
    let mut model = launched(MIDI_ONLY);
    let was = model.debug;
    press(&mut model, 'd');
    assert_eq!(model.glance().debug, !was);
}

#[test]
fn tab_steps_a_nodes_channels_then_the_next_tapped_node() {
    let mut model = launched(MIDI_ONLY);
    let out = model.focus;
    press_key(&mut model, Key::Tab);
    assert_eq!(model.scope.pick, Pick::Channel(0));
    press_key(&mut model, Key::Tab);
    assert_eq!(model.scope.pick, Pick::Channel(1));
    assert_eq!(model.focus, out);
    press_key(&mut model, Key::Tab);
    assert_eq!(role(&model), Role::Instrument(0));
    assert_eq!(
        model.scope,
        Selection {
            stream: 2,
            pick: Pick::Mix
        }
    );
}

#[test]
fn tab_in_normal_moves_off_a_mono_voice_to_the_next_tapped_node() {
    let mut model = launched(DEFAULT_SCENE);
    press_key(&mut model, Key::Esc);
    assert!(press_key(&mut model, Key::Tab).is_empty());
    assert_eq!(role(&model), Role::Output);
    assert_eq!(model.mode, Mode::Normal);
}

#[test]
fn the_glance_shows_mode_and_focus() {
    let mut model = launched(DEFAULT_SCENE);
    let before = model.glance();
    assert_eq!((before.mode, before.focus), (model.mode, model.focus));
    press_key(&mut model, Key::Esc);
    assert_eq!(model.glance().mode, Mode::Normal);
}

#[test]
fn tab_on_the_only_tapped_node_cycles_back_to_its_mix() {
    let mut model = launched(MIDI_ONLY);
    for node in &mut model.topology.nodes {
        if node.role != Role::Output {
            node.stream = None;
        }
    }
    let out = model.focus;
    let picks: Vec<_> = (0..3)
        .map(|_| {
            press_key(&mut model, Key::Tab);
            model.scope.pick
        })
        .collect();
    assert_eq!(picks, [Pick::Channel(0), Pick::Channel(1), Pick::Mix]);
    assert_eq!(model.focus, out);
}

#[test]
fn tab_in_instrument_neither_moves_focus_nor_leaves() {
    let mut model = launched(DEFAULT_SCENE);
    let before = model.focus;
    assert!(press_key(&mut model, Key::Tab).is_empty());
    assert_eq!((model.mode, model.focus), (Mode::Instrument, before));
}

#[test]
fn the_quit_prompt_clears_the_notice() {
    let mut model = launched(MIDI_ONLY);
    model.asking = true;
    model.notice = Some("left from before");
    press(&mut model, 'n');
    assert!(!model.asking);
    assert_eq!(model.notice, None);
}

fn repeat_key(model: &mut Model, key: Key) -> Vec<Cmd> {
    let stroke = Stroke {
        key,
        kind: Kind::Repeat,
        ctrl: false,
    };
    send(model, Msg::Key(stroke, read()))
}

#[test]
fn a_held_key_keeps_scrolling_the_focused_log() {
    let mut model = on_the_log();
    let voice = model.focus;
    press_key(&mut model, Key::Up);
    repeat_key(&mut model, Key::Up);
    press(&mut model, 'k');
    repeat_key(&mut model, Key::Char('k'));
    assert_eq!(model.scroll.lines, 4);
    assert!(model.on_log);
    assert_eq!(model.focus, voice);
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
fn a_click_focuses_a_node() {
    let mut model = launched(TWO_VOICES_ONE_KEYBOARD);
    press_key(&mut model, Key::Esc);
    let second = model.grid.row_voice(2).unwrap();
    assert!(click(&mut model, Target::Node(second)).is_empty());
    assert_eq!((model.focus, model.mode), (second, Mode::Normal));
    assert_eq!(model.glance().focus, second);
}

#[test]
fn a_click_leaves_instrument_and_releases_held_notes() {
    let mut model = launched_fixed(DEFAULT_SCENE);
    press(&mut model, 'a');
    let out = node_of(&model, Role::Output);
    let cmds = click(&mut model, Target::Node(out));
    assert_eq!((model.focus, model.mode), (out, Mode::Normal));
    assert!(cmds
        .iter()
        .any(|c| matches!(c, Cmd::Play(Event::AllNotesOff { .. }, _))));
    assert!(tick_after_gate(&mut model).is_empty()); // nothing ends twice
}

#[test]
fn a_click_on_the_played_voice_stays_in_instrument() {
    let mut model = launched(DEFAULT_SCENE);
    let voice = model.focus;
    assert!(click(&mut model, Target::Node(voice)).is_empty());
    assert_eq!((model.focus, model.mode), (voice, Mode::Instrument));
}

#[test]
fn a_click_past_the_last_node_does_nothing() {
    let mut model = launched(DEFAULT_SCENE);
    let before = (model.focus, model.mode);
    let past = model.topology.nodes.len();
    assert!(click(&mut model, Target::Node(past)).is_empty());
    assert_eq!((model.focus, model.mode), before);
}

/// `DEFAULT_SCENE` in `NORMAL` with the log focused by a down move off
/// the bottom of the voice column.
fn on_the_log() -> Model {
    let mut model = launched(DEFAULT_SCENE);
    assert!(model.debug);
    press_key(&mut model, Key::Esc);
    press(&mut model, 'j');
    model
}

#[test]
fn a_down_move_past_the_last_line_focuses_the_log() {
    let mut model = launched(DEFAULT_SCENE);
    press_key(&mut model, Key::Esc);
    let voice = model.focus;
    assert!(!model.on_log);
    press(&mut model, 'j');
    assert!(model.on_log);
    assert!(model.glance().on_log);
    assert_eq!((model.focus, model.mode), (voice, Mode::Normal));
}

#[test]
fn a_down_arrow_past_the_last_line_leaves_instrument_for_the_log() {
    let mut model = launched(DEFAULT_SCENE);
    press(&mut model, 'a');
    let cmds = press_key(&mut model, Key::Down);
    assert!(model.on_log);
    assert_eq!(model.mode, Mode::Normal);
    assert!(cmds
        .iter()
        .any(|c| matches!(c, Cmd::Play(Event::AllNotesOff { .. }, _))));
}

#[test]
fn a_down_move_past_the_last_line_with_the_debug_pane_hidden_stays() {
    let mut model = launched(DEFAULT_SCENE);
    press_key(&mut model, Key::Esc);
    press(&mut model, 'd');
    let voice = model.focus;
    press(&mut model, 'j');
    assert!(!model.on_log);
    assert_eq!(model.focus, voice);
}

#[test]
fn j_and_k_scroll_the_log_while_it_has_focus() {
    let mut model = on_the_log();
    let voice = model.focus;
    press(&mut model, 'k');
    press(&mut model, 'k');
    press(&mut model, 'j');
    assert_eq!(model.scroll.lines, 1);
    press_key(&mut model, Key::Up);
    press_key(&mut model, Key::Up);
    press_key(&mut model, Key::Down);
    assert_eq!(model.scroll.lines, 2);
    assert!(model.on_log);
    assert_eq!(model.focus, voice);
}

#[test]
fn h_and_l_do_nothing_while_the_log_has_focus() {
    let mut model = on_the_log();
    let voice = model.focus;
    press(&mut model, 'h');
    press(&mut model, 'l');
    assert!(model.on_log);
    assert_eq!((model.focus, model.scroll.lines), (voice, 0));
}

#[test]
fn page_keys_scroll_the_log_while_it_has_focus() {
    let mut model = on_the_log();
    press_key(&mut model, Key::PageUp);
    assert_eq!(model.scroll.lines, 4);
    press_key(&mut model, Key::Home);
    assert_eq!(model.scroll.jump, Jump::Top);
}

#[test]
fn escape_returns_focus_to_the_tree() {
    let mut model = on_the_log();
    let voice = model.focus;
    press_key(&mut model, Key::Esc);
    assert!(!model.on_log);
    assert_eq!((model.focus, model.mode), (voice, Mode::Normal));
    // moves are the tree's again
    press(&mut model, 'h');
    assert_eq!(role(&model), Role::Keyboard);
}

#[test]
fn a_click_on_the_log_focuses_it_and_one_on_the_tree_returns() {
    let mut model = launched(DEFAULT_SCENE);
    let voice = model.focus;
    click(&mut model, Target::Log);
    assert!(model.on_log);
    assert_eq!((model.focus, model.mode), (voice, Mode::Normal));
    click(&mut model, Target::Tree);
    assert!(!model.on_log);
    assert_eq!(model.focus, voice);
}

#[test]
fn a_click_on_the_log_leaves_instrument_and_releases_held_notes() {
    let mut model = launched_fixed(DEFAULT_SCENE);
    press(&mut model, 'a');
    let cmds = click(&mut model, Target::Log);
    assert!(model.on_log);
    assert_eq!(model.mode, Mode::Normal);
    assert!(cmds
        .iter()
        .any(|c| matches!(c, Cmd::Play(Event::AllNotesOff { .. }, _))));
}

#[test]
fn a_click_on_a_node_returns_from_the_log_to_that_node() {
    let mut model = on_the_log();
    let out = node_of(&model, Role::Output);
    click(&mut model, Target::Node(out));
    assert!(!model.on_log);
    assert_eq!(model.focus, out);
}

#[test]
fn a_click_on_a_hidden_log_does_nothing() {
    let mut model = launched(DEFAULT_SCENE);
    model.debug = false;
    assert!(click(&mut model, Target::Log).is_empty());
    assert!(!model.on_log);
    assert_eq!(model.mode, Mode::Instrument);
}

#[test]
fn d_hides_the_log_and_returns_focus_to_the_tree() {
    let mut model = on_the_log();
    let voice = model.focus;
    press(&mut model, 'd');
    assert!(!model.debug);
    assert!(!model.on_log);
    assert_eq!(model.focus, voice);
}

#[test]
fn i_from_the_log_plays_the_focused_voice() {
    let mut model = on_the_log();
    press(&mut model, 'i');
    assert_eq!(model.mode, Mode::Instrument);
    assert!(!model.on_log);
}

#[test]
fn the_wheel_scrolls_the_log_without_moving_focus() {
    let mut model = launched(DEFAULT_SCENE);
    let before = (model.focus, model.mode, model.on_log);
    assert!(send(&mut model, Msg::Scroll(2)).is_empty());
    assert_eq!(model.scroll.lines, 2);
    assert_eq!((model.focus, model.mode, model.on_log), before);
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
    assert_eq!(model.mode, Mode::Normal);
    assert!(notes_off(&first) && !sound_off(&first));
    assert!(sound_off(&press_key(&mut model, Key::Esc)));
}

#[test]
fn an_escape_that_returns_focus_from_the_log_counts_toward_the_double_tap() {
    let mut model = launched(DEFAULT_SCENE);
    // a click, not an escape, so no tap is pending
    click(&mut model, Target::Log);
    let first = press_key(&mut model, Key::Esc);
    assert!(!model.on_log);
    assert!(notes_off(&first) && !sound_off(&first));
    let second = press_key(&mut model, Key::Esc);
    assert!(sound_off(&second));
    assert_eq!(model.mode, Mode::Normal);
}
