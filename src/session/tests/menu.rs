//! The scene menu, which is only navigation.

use std::path::Path;

use super::*;
use crate::graph::Monitor;
use crate::input::keyboard::Action;

/// `navigate.up` and `navigate.down` rebound to `p` and `n`, away from the
/// defaults, which the menu also moves by.
fn rebound() -> Model {
    let mut model = model();
    let mut keymap = model.keyboard.keymap().clone();
    keymap.navigate.left = vec![Key::Char('h')];
    keymap.navigate.up = vec![Key::Char('p')];
    keymap.navigate.down = vec![Key::Char('n')];
    keymap.navigate.select = vec![Key::Enter];
    keymap.stop = vec![Key::Esc];
    model.keyboard = Keyboard::new(keymap, Gating::Held);
    model
}

fn stroke(key: Key, kind: Kind) -> Msg {
    Msg::Key(
        Stroke {
            key,
            kind,
            ctrl: false,
        },
        read(),
    )
}

fn released(ch: char) -> Msg {
    stroke(Key::Char(ch), Kind::Release)
}

fn opened() -> Model {
    let mut model = rebound();
    assert!(send(&mut model, Msg::Click(Target::Bar, read())).is_empty());
    assert_eq!(model.ui.overlay, Overlay::Menu);
    model
}

fn plays(cmds: &[Cmd]) -> bool {
    cmds.iter()
        .any(|cmd| matches!(cmd, Cmd::Play(Event::NoteOn { .. }, _)))
}

#[test]
fn navigate_up_and_down_move_the_cursor_as_rebound() {
    let mut model = opened();
    assert_eq!(model.ui.menu.cursor, 0);
    send(&mut model, key('n', false));
    send(&mut model, key('n', false));
    send(&mut model, key('p', false));
    assert_eq!(model.ui.menu.cursor, 1);
    // the keys they were rebound away from move nothing
    for msg in [named(Key::Down), key('j', false), key('k', false)] {
        send(&mut model, msg);
    }
    assert_eq!(model.ui.menu.cursor, 1);
    assert_eq!(model.ui.scroll, Scroll::default());
}

#[test]
fn a_held_move_keeps_moving() {
    let mut model = opened();
    send(&mut model, stroke(Key::Char('n'), Kind::Repeat));
    send(&mut model, stroke(Key::Char('n'), Kind::Repeat));
    assert_eq!(model.ui.menu.cursor, 2);
}

#[test]
fn select_picks_the_scene_under_the_cursor() {
    let mut model = opened();
    send(&mut model, key('n', false));
    assert!(quits(&mut model, named(Key::Enter)));
    assert_eq!(model.ui.menu.chosen, Some(1));
    assert_ne!(model.ui.overlay, Overlay::Menu);
}

#[test]
fn the_menu_cursor_stops_at_either_end() {
    let mut model = opened();
    send(&mut model, key('p', false));
    assert_eq!(model.ui.menu.cursor, 0);
    for _ in 0..5 {
        send(&mut model, key('n', false));
    }
    assert_eq!(model.ui.menu.cursor, 2);
}

#[test]
fn home_end_and_the_page_keys_move_the_menu_cursor() {
    let mut model = opened();
    model.ui.menu.count = 10;
    send(&mut model, Msg::MenuRows(3));
    send(&mut model, named(Key::PageDown));
    assert_eq!(model.ui.menu.cursor, 3);
    send(&mut model, named(Key::End));
    assert_eq!(model.ui.menu.cursor, 9);
    send(&mut model, named(Key::PageUp));
    assert_eq!(model.ui.menu.cursor, 6);
    send(&mut model, named(Key::Home));
    assert_eq!(model.ui.menu.cursor, 0);
    assert_eq!(model.ui.scroll, Scroll::default());
}

#[test]
fn the_playing_scene_chosen_again_only_shuts_the_menu() {
    let mut model = opened();
    assert!(!quits(&mut model, named(Key::Enter)));
    assert_eq!(model.ui.menu.chosen, None);
    assert_ne!(model.ui.overlay, Overlay::Menu);
}

#[test]
fn stop_shuts_it() {
    let mut model = opened();
    send(&mut model, named(Key::Esc));
    assert_ne!(model.ui.overlay, Overlay::Menu);
    assert_eq!(model.ui.menu.chosen, None);
}

#[test]
fn quit_now_still_quits_from_the_open_menu() {
    let mut model = opened();
    assert!(quits(&mut model, key('c', true)));
    assert_eq!(model.ui.menu.chosen, None);
}

#[test]
fn the_open_menu_takes_presses_whole_in_either_mode() {
    for mode in [Mode::Instrument, Mode::Navigate] {
        let mut model = opened();
        model.ui.mode = mode;
        assert!(send(&mut model, key('a', false)).is_empty(), "{mode:?}");
        let focus = model.ui.node;
        send(&mut model, key('h', false));
        assert_eq!(model.ui.node, focus, "{mode:?}");
        assert_eq!(model.ui.overlay, Overlay::Menu, "{mode:?}");
    }
}

#[test]
fn note_keys_play_again_once_it_shuts() {
    let mut model = opened();
    assert_eq!(model.ui.mode, Mode::Instrument);
    send(&mut model, named(Key::Esc));
    // stop only shut the menu: the mode stays
    assert_eq!(model.ui.mode, Mode::Instrument);
    assert!(plays(&send(&mut model, key('a', false))));
    send(&mut model, released('a'));
    let mut model = opened();
    send(&mut model, named(Key::Enter));
    assert!(plays(&send(&mut model, key('a', false))));
}

#[test]
fn a_note_held_when_the_menu_opens_still_ends() {
    let mut model = rebound();
    send(&mut model, key('a', false));
    send(&mut model, Msg::Click(Target::Bar, read()));
    assert_eq!(
        send(&mut model, released('a')),
        vec![Cmd::Play(
            Event::NoteOff {
                instrument: 0,
                note: 60,
            },
            Origin::Key { read: read() },
        )]
    );
}

#[test]
fn a_menu_with_no_scenes_never_opens() {
    let mut model = rebound();
    model.ui.menu = Menu::default();
    send(&mut model, Msg::Click(Target::Bar, read()));
    assert_ne!(model.ui.overlay, Overlay::Menu);
}

#[test]
fn scenes_find_the_playing_one_by_where_it_is() {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join("scene");
    std::fs::create_dir(&dir).unwrap();
    for name in ["default", "lick"] {
        std::fs::write(dir.join(format!("{name}.lua")), "").unwrap();
    }
    let elsewhere = home.path().join("lick.lua");
    let scenes = |path: Option<&Path>| Scenes::new(Some(home.path()), path).unwrap();

    let default = scenes(None);
    assert_eq!(default.names, ["default", "lick"]);
    assert_eq!(
        (default.current, default.label.as_str()),
        (Some(0), "default")
    );
    let lick = scenes(Some(&dir.join("lick.lua")));
    assert_eq!((lick.current, lick.label.as_str()), (Some(1), "lick"));
    // the same name outside scene/ is not the listed one
    let other = scenes(Some(&elsewhere));
    assert_eq!((other.current, other.label.as_str()), (None, "lick"));

    let (at, path) = default.at(1).unwrap();
    assert_eq!((at.current, at.label.as_str()), (Some(1), "lick"));
    assert_eq!(path, dir.join("lick.lua"));
    assert!(default.at(2).is_none());
}

#[test]
fn without_a_home_there_is_nothing_to_switch_to() {
    let scenes = Scenes::new(None, None).unwrap();
    assert!(scenes.names.is_empty());
    assert_eq!((scenes.current, scenes.label.as_str()), (None, "default"));
    assert!(scenes.at(0).is_none());
}

const TWO_VOICES: &str = r"
local a, b = daw.instrument({}), daw.instrument({})
local keys = daw.input.keyboard({})
keys:connect(a)
keys:connect(b)
return daw.scene({ input = { keys } })
";

#[test]
fn a_switch_rebuilds_the_graph_for_the_new_scene() {
    let tui = mode::tui();
    let mut before = mode::started(
        mode::DEFAULT_SCENE,
        false,
        Gating::Held,
        &tui,
        Persisted::first(&tui, Severity::Info),
    );
    before.ui.verbosity = Severity::Warn;
    before.ui.zoomed = true;
    before.ui.mode = Mode::Navigate;
    before.ui.node = before.topology.nodes.len() - 1;
    // as `Session::switch` opens the chosen scene
    let after = mode::started(TWO_VOICES, false, Gating::Held, &tui, before.persisted());
    let voices = |model: &Model| {
        model
            .topology
            .nodes
            .iter()
            .filter(|node| matches!(node.role, Role::Instrument(_)))
            .count()
    };
    assert_eq!((voices(&before), voices(&after)), (1, 2));
    assert_ne!(after.topology.nodes.len(), before.topology.nodes.len());
    let nodes = after.topology.nodes.len();
    let lines: Vec<usize> = (0..nodes).map(|node| after.grid.line(node)).collect();
    assert_eq!(lines.iter().max(), Some(&1));
    assert_eq!((after.ui.mode, after.ui.zoomed), (Mode::Instrument, false));
    assert_eq!(after.topology.nodes[after.ui.node].role, Role::Keyboard);
    assert_eq!(after.ui.verbosity, Severity::Warn);
}

#[test]
fn the_diagnostics_pane_shows_at_first_launch_as_the_setting_says() {
    for visible in [true, false] {
        let mut tui = mode::tui();
        tui.diagnostics_visible = visible;
        let first = Persisted::first(&tui, Severity::Info);
        let model = mode::started(mode::DEFAULT_SCENE, false, Gating::Held, &tui, first);
        assert_eq!(model.ui.diagnostics, visible);
    }
}

#[test]
fn the_diagnostics_pane_stays_as_it_was_across_a_switch() {
    for visible in [true, false] {
        let mut tui = mode::tui();
        tui.diagnostics_visible = visible;
        let first = Persisted::first(&tui, Severity::Info);
        let mut before = mode::started(mode::DEFAULT_SCENE, false, Gating::Held, &tui, first);
        before.ui.mode = Mode::Navigate;
        mode::press(&mut before, 'd');
        assert_eq!(before.ui.diagnostics, !visible);
        // as `Session::switch` opens the chosen scene
        let after = mode::started(TWO_VOICES, false, Gating::Held, &tui, before.persisted());
        assert_eq!(after.ui.diagnostics, !visible, "{visible}");
    }
}

/// Playing morph on the graph's top line, with scenes to pick from.
fn on_top() -> Model {
    let mut model = mode::launched(mode::DEFAULT_SCENE);
    model.ui.menu = Menu {
        count: 2,
        current: Some(0),
        ..Menu::default()
    };
    model
}

#[test]
fn up_from_the_top_line_focuses_the_scene_title() {
    let mut model = on_top();
    let voice = model.ui.node;
    assert_eq!(model.grid.line(voice), 0);
    // the arrow leaves INSTRUMENT, as any move does, and releases its notes
    mode::press(&mut model, 'a');
    let cmds = mode::press_key(&mut model, Key::Up);
    assert!(cmds
        .iter()
        .any(|cmd| matches!(cmd, Cmd::Play(Event::AllNotesOff { .. }, _))));
    assert_eq!(model.ui.focus, Focus::Scene);
    assert_eq!((model.ui.mode, model.ui.node), (Mode::Navigate, voice));
    mode::press(&mut model, 'k');
    assert_eq!(model.ui.focus, Focus::Scene);
}

#[test]
fn down_or_right_off_the_title_returns_and_left_stays() {
    for back in [
        key('j', false),
        named(Key::Down),
        key('l', false),
        named(Key::Right),
    ] {
        let mut model = on_top();
        let voice = model.ui.node;
        model.ui.mode = Mode::Navigate;
        mode::press(&mut model, 'k');
        mode::press(&mut model, 'h');
        assert_eq!((model.ui.focus, model.ui.node), (Focus::Scene, voice));
        send(&mut model, back);
        assert_eq!(
            (model.ui.focus, model.ui.node, model.ui.mode),
            (Focus::Node, voice, Mode::Navigate),
            "{back:?}"
        );
    }
}

#[test]
fn up_below_the_top_line_moves_through_the_graph() {
    let mut model = on_top();
    model.ui.mode = Mode::Navigate;
    let midi = model
        .topology
        .nodes
        .iter()
        .position(|node| node.role == Role::Midi)
        .unwrap();
    model.ui.node = midi;
    assert_eq!(model.grid.line(midi), 1);
    mode::press(&mut model, 'k');
    assert_ne!(model.ui.focus, Focus::Scene);
    assert_eq!(model.grid.line(model.ui.node), 0);
}

#[test]
fn select_on_the_title_opens_the_menu() {
    let mut model = on_top();
    mode::press_key(&mut model, Key::Up);
    assert_ne!(model.ui.overlay, Overlay::Menu);
    mode::press_key(&mut model, Key::Enter);
    assert_eq!(model.ui.overlay, Overlay::Menu);
    // the menu's keys apply while it is open
    mode::press_key(&mut model, Key::Down);
    assert_eq!(model.ui.menu.cursor, 1);
    mode::press_key(&mut model, Key::Esc);
    assert_ne!(model.ui.overlay, Overlay::Menu);
    assert_eq!(model.ui.focus, Focus::Scene);
    // select in the open menu picks, and never enters INSTRUMENT
    mode::press_key(&mut model, Key::Enter);
    mode::press_key(&mut model, Key::Down);
    assert!(quits(&mut model, named(Key::Enter)));
    assert_eq!(model.ui.menu.chosen, Some(1));
    assert_eq!(model.ui.mode, Mode::Navigate);
}

#[test]
fn select_off_the_title_opens_nothing() {
    let mut model = on_top();
    model.ui.mode = Mode::Navigate;
    // the sum neither plays nor opens anything
    model.ui.node = mode::node_of(&model, Role::Sum);
    let select = mode::bound(&model, Action::Select);
    mode::press_key(&mut model, select);
    assert_ne!(model.ui.overlay, Overlay::Menu);
    assert_eq!(model.ui.mode, Mode::Navigate);
}

#[test]
fn i_and_select_enter_instrument_on_a_voice_and_i_on_the_title_does_nothing() {
    for enter in [key('i', false), named(Key::Enter)] {
        let mut model = on_top();
        let voice = model.ui.node;
        model.ui.mode = Mode::Navigate;
        send(&mut model, enter);
        assert_eq!((model.ui.mode, model.ui.node), (Mode::Instrument, voice));
        assert_ne!(model.ui.overlay, Overlay::Menu);
    }
    let mut model = on_top();
    mode::press_key(&mut model, Key::Up);
    mode::press(&mut model, 'i');
    assert_ne!(model.ui.overlay, Overlay::Menu);
    assert_eq!(model.ui.focus, Focus::Scene);
}

#[test]
fn a_click_on_the_log_takes_focus_off_the_title() {
    let mut model = on_top();
    mode::press_key(&mut model, Key::Up);
    assert_eq!(model.ui.focus, Focus::Scene);
    send(&mut model, Msg::Click(Target::Log, read()));
    assert_eq!(model.ui.focus, Focus::Log);
}

/// The name the `a_named_voice*` scenes give the voice they share.
const SHARED: &str = "shared";
const NAMED_VOICE: &str = include_str!("../../../tests/lua/cases/a_named_voice.lua");
const NAMED_VOICE_AND_ANOTHER: &str =
    include_str!("../../../tests/lua/cases/a_named_voice_and_another.lua");
const NAMED_VOICE_SHOWS_ITS_TUNER: &str =
    include_str!("../../../tests/lua/cases/a_named_voice_shows_its_tuner.lua");

/// `NAMED_VOICE` in `NAVIGATE` with the shared voice focused.
fn on_the_shared_voice(tui: &crate::spec::TuiConfig) -> Model {
    let first = Persisted::first(tui, Severity::Info);
    let mut model = mode::started(NAMED_VOICE, false, Gating::Held, tui, first);
    model.ui.mode = Mode::Navigate;
    model.ui.node = labelled(&model, Role::Instrument(0), SHARED);
    model
}

/// Presses the key the model's keymap binds to `monitor`.
fn toggle(model: &mut Model, monitor: Monitor) {
    let key = mode::bound(model, Action::Toggle(monitor));
    mode::press_key(model, key);
}

fn only(monitor: Monitor) -> [bool; Monitor::COUNT] {
    let mut shown = [false; Monitor::COUNT];
    shown[monitor as usize] = true;
    shown
}

fn labelled(model: &Model, role: Role, label: &str) -> usize {
    model
        .topology
        .nodes
        .iter()
        .position(|node| {
            std::mem::discriminant(&node.role) == std::mem::discriminant(&role)
                && node.label == label
        })
        .unwrap()
}

#[test]
fn monitor_toggles_stay_on_a_node_the_next_scene_shares() {
    let tui = mode::tui();
    let mut before = on_the_shared_voice(&tui);
    toggle(&mut before, Monitor::Spectrum);
    toggle(&mut before, Monitor::Peak);
    let voice = before.shown.get(before.ui.node);
    assert_ne!(voice, tui.monitor_show.voice);
    before.ui.node = mode::node_of(&before, Role::Output);
    toggle(&mut before, Monitor::Tuner);
    let out = before.shown.get(before.ui.node);
    assert_ne!(out, tui.monitor_show.out);

    let after = mode::started(
        NAMED_VOICE_AND_ANOTHER,
        false,
        Gating::Held,
        &tui,
        before.persisted(),
    );
    let shared = labelled(&after, Role::Instrument(0), SHARED);
    assert_eq!(after.shown.get(shared), voice);
    assert_eq!(after.shown.get(mode::node_of(&after, Role::Output)), out);
    // the voice it did not have starts from the settings
    let other = after
        .topology
        .nodes
        .iter()
        .position(|node| matches!(node.role, Role::Instrument(_)) && node.label != SHARED)
        .unwrap();
    assert_eq!(after.shown.get(other), tui.monitor_show.voice);
}

const MORPH_SHOWS_ITS_TUNER: &str = r"
local morph = daw.instrument.morph
local keys = daw.input.keyboard({})
keys:connect(morph)
keys:connect(daw.instrument({}))
return daw.scene({ input = { keys }, show = { [morph] = { daw.monitor.tuner } } })
";

#[test]
fn a_scenes_show_beats_the_settings_for_its_instrument() {
    let tui = mode::tui();
    let first = Persisted::first(&tui, Severity::Info);
    let model = mode::started(MORPH_SHOWS_ITS_TUNER, false, Gating::Held, &tui, first);
    let morph = labelled(&model, Role::Instrument(0), "morph");
    // oscilloscope, spectrum, peak, peak_history, tuner
    assert_eq!(model.shown.get(morph), [false, false, false, false, true]);
    let other = model
        .topology
        .nodes
        .iter()
        .position(|node| matches!(node.role, Role::Instrument(_)) && node.label != "morph")
        .unwrap();
    assert_eq!(model.shown.get(other), tui.monitor_show.voice);
}

/// Settings under which a voice starts with every monitor but the one
/// `NAMED_VOICE_SHOWS_ITS_TUNER` shows, so the two never read alike.
fn tui_unlike_the_scenes_show() -> crate::spec::TuiConfig {
    let mut tui = mode::tui();
    tui.monitor_show.voice = only(Monitor::Tuner).map(|on| !on);
    tui
}

#[test]
fn toggles_carried_across_a_switch_beat_a_scenes_show() {
    let tui = tui_unlike_the_scenes_show();
    let mut before = on_the_shared_voice(&tui);
    toggle(&mut before, Monitor::Spectrum);
    let toggled = before.shown.get(before.ui.node);
    assert_ne!(toggled, tui.monitor_show.voice);
    assert_ne!(toggled, only(Monitor::Tuner));
    let after = mode::started(
        NAMED_VOICE_SHOWS_ITS_TUNER,
        false,
        Gating::Held,
        &tui,
        before.persisted(),
    );
    let shared = labelled(&after, Role::Instrument(0), SHARED);
    assert_eq!(after.shown.get(shared), toggled);
}

#[test]
fn a_scenes_show_beats_monitors_left_as_they_started() {
    let tui = tui_unlike_the_scenes_show();
    let mut before = on_the_shared_voice(&tui);
    // toggled and back counts as untouched
    toggle(&mut before, Monitor::Spectrum);
    assert_ne!(before.shown.get(before.ui.node), tui.monitor_show.voice);
    toggle(&mut before, Monitor::Spectrum);
    assert_eq!(before.shown.get(before.ui.node), tui.monitor_show.voice);
    let after = mode::started(
        NAMED_VOICE_SHOWS_ITS_TUNER,
        false,
        Gating::Held,
        &tui,
        before.persisted(),
    );
    let shared = labelled(&after, Role::Instrument(0), SHARED);
    assert_eq!(after.shown.get(shared), only(Monitor::Tuner));
}

fn click(model: &mut Model, node: usize) -> Vec<Cmd> {
    send(model, Msg::Click(Target::Node(node), read()))
}

#[test]
fn a_click_on_the_sum_only_focuses_it() {
    let mut model = on_top();
    let sum = mode::node_of(&model, Role::Sum);
    assert_eq!(model.ui.mode, Mode::Instrument);
    click(&mut model, sum);
    assert_eq!((model.ui.node, model.ui.mode), (sum, Mode::Navigate));
    assert_ne!(model.ui.overlay, Overlay::Menu);
    assert!(model.ui.notice.is_none());
}

#[test]
fn a_click_off_the_title_takes_focus_from_it_and_selects_what_it_lands_on() {
    let mut model = on_top();
    let voice = model.ui.node;
    mode::press_key(&mut model, Key::Up);
    assert_eq!(model.ui.focus, Focus::Scene);
    click(&mut model, voice);
    assert_ne!(model.ui.focus, Focus::Scene);
    assert_ne!(model.ui.overlay, Overlay::Menu);
    assert_eq!(model.ui.mode, Mode::Instrument);
}
