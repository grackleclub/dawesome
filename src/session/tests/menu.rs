//! The scene menu, which is only navigation: opened from its title, by a
//! click or by `navigate.select` with the title focused; moved by
//! `navigate.up` and `navigate.down`, picked from by `navigate.select`, and
//! shut by `stop`.

use std::path::Path;

use super::*;

/// `model()` with `navigate.up` and `navigate.down` rebound away from `j`,
/// `k` and the arrows, which moves the menu too: `p` up, `n` down; enter
/// selects, esc stops.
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
    assert!(send(&mut model, Msg::SceneMenu).is_empty());
    assert!(model.glance().ui.menu.open);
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
    // nor did the log scroll under it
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
    assert!(!model.ui.menu.open);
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
fn the_playing_scene_chosen_again_only_shuts_the_menu() {
    let mut model = opened();
    assert!(!quits(&mut model, named(Key::Enter)));
    assert_eq!(model.ui.menu.chosen, None);
    assert!(!model.ui.menu.open);
}

#[test]
fn stop_shuts_it() {
    let mut model = opened();
    send(&mut model, named(Key::Esc));
    assert!(!model.ui.menu.open);
    assert_eq!(model.ui.menu.chosen, None);
}

#[test]
fn ctrl_s_no_longer_opens_or_shuts_it() {
    let mut model = rebound();
    send(&mut model, key('s', true));
    assert!(!model.ui.menu.open);
    let mut model = opened();
    send(&mut model, key('s', true));
    assert!(model.ui.menu.open);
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
        // a NAVIGATE key does nothing behind it either
        let focus = model.ui.node;
        send(&mut model, key('h', false));
        assert_eq!(model.ui.node, focus, "{mode:?}");
        assert!(model.ui.menu.open, "{mode:?}");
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
    send(&mut model, Msg::SceneMenu);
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
    send(&mut model, Msg::SceneMenu);
    assert!(!model.ui.menu.open);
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
fn a_switch_rebuilds_the_tree_for_the_new_scene() {
    let tui = mode::tui();
    let mut before = mode::started(
        mode::DEFAULT_SCENE,
        false,
        Gating::Held,
        &tui,
        Carried::first(&tui, Severity::Info),
    );
    // left as the player had it
    before.ui.verbosity = Severity::Warn;
    before.ui.zoomed = true;
    before.ui.mode = Mode::Navigate;
    before.ui.node = before.topology.nodes.len() - 1;
    // the model `Session::switch` opens the chosen scene with
    let after = mode::started(TWO_VOICES, false, Gating::Held, &tui, before.carried());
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
    let mut published = Vec::new();
    after.published.read(&mut published);
    assert_eq!(published.len(), nodes);
    // the second voice on a line of its own
    let lines: Vec<usize> = (0..nodes).map(|node| after.grid.line(node)).collect();
    assert_eq!(lines.iter().max(), Some(&1));
    // launched afresh, on the new scene's first voice
    assert_eq!((after.ui.mode, after.ui.zoomed), (Mode::Instrument, false));
    assert_eq!(
        after.topology.nodes[after.ui.node].role,
        Role::Instrument(0)
    );
    // the log stays up at the level it was shown at
    assert_eq!(after.ui.verbosity, Severity::Warn);
}

#[test]
fn the_diagnostics_pane_shows_at_first_launch_as_the_setting_says() {
    for visible in [true, false] {
        let mut tui = mode::tui();
        tui.diagnostics_visible = visible;
        let first = Carried::first(&tui, Severity::Info);
        let model = mode::started(mode::DEFAULT_SCENE, false, Gating::Held, &tui, first);
        assert_eq!(model.ui.diagnostics, visible);
    }
}

#[test]
fn the_diagnostics_pane_stays_as_it_was_across_a_switch() {
    for visible in [true, false] {
        let mut tui = mode::tui();
        tui.diagnostics_visible = visible;
        let first = Carried::first(&tui, Severity::Info);
        let mut before = mode::started(mode::DEFAULT_SCENE, false, Gating::Held, &tui, first);
        // the player turns it the other way with its key
        before.ui.mode = Mode::Navigate;
        mode::press(&mut before, 'd');
        assert_eq!(before.ui.diagnostics, !visible);
        // the model `Session::switch` opens the chosen scene with
        let after = mode::started(TWO_VOICES, false, Gating::Held, &tui, before.carried());
        assert_eq!(after.glance().ui.diagnostics, !visible, "{visible}");
    }
}

/// The default scene, launched playing morph on the tree's top line, with
/// scenes to pick from.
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
    assert_eq!(model.glance().ui.focus, Focus::Scene);
    assert_eq!((model.ui.mode, model.ui.node), (Mode::Navigate, voice));
    // up again goes nowhere
    mode::press(&mut model, 'k');
    assert_eq!(model.ui.focus, Focus::Scene);
}

#[test]
fn normal_up_reaches_the_title_and_normal_down_returns() {
    let mut model = on_top();
    let voice = model.ui.node;
    model.ui.mode = Mode::Navigate;
    mode::press(&mut model, 'k');
    assert_eq!(model.ui.focus, Focus::Scene);
    // a move left goes nowhere
    mode::press(&mut model, 'h');
    assert_eq!((model.ui.focus, model.ui.node), (Focus::Scene, voice));
    mode::press(&mut model, 'j');
    assert_ne!(model.glance().ui.focus, Focus::Scene);
    assert_eq!(model.ui.node, voice);
    // the arrow returns too
    mode::press(&mut model, 'k');
    mode::press_key(&mut model, Key::Down);
    assert_eq!((model.ui.focus, model.ui.node), (Focus::Node, voice));
}

#[test]
fn right_off_the_title_returns_as_down_does() {
    let mut model = on_top();
    let voice = model.ui.node;
    model.ui.mode = Mode::Navigate;
    mode::press(&mut model, 'k');
    assert_eq!(model.ui.focus, Focus::Scene);
    mode::press(&mut model, 'l');
    assert_eq!((model.ui.focus, model.ui.node), (Focus::Node, voice));
    // the arrow returns too
    mode::press(&mut model, 'k');
    assert_eq!(model.ui.focus, Focus::Scene);
    mode::press_key(&mut model, Key::Right);
    assert_eq!((model.ui.focus, model.ui.node), (Focus::Node, voice));
    assert_eq!(model.ui.mode, Mode::Navigate);
}

#[test]
fn up_below_the_top_line_moves_through_the_tree() {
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
    assert!(!model.ui.menu.open);
    mode::press_key(&mut model, Key::Enter);
    assert!(model.glance().ui.menu.open);
    // the menu's keys apply while it is open
    mode::press_key(&mut model, Key::Down);
    assert_eq!(model.ui.menu.cursor, 1);
    mode::press_key(&mut model, Key::Esc);
    assert!(!model.ui.menu.open);
    // and the title keeps focus once it shuts
    assert_eq!(model.ui.focus, Focus::Scene);
}

#[test]
fn select_off_the_title_opens_nothing() {
    let mut model = on_top();
    model.ui.mode = Mode::Navigate;
    // on the sum, which neither plays nor opens anything
    model.ui.node = labelled(&model, Role::Sum, "Σ");
    mode::press_key(&mut model, Key::Enter);
    assert!(!model.ui.menu.open);
    assert_eq!(model.ui.mode, Mode::Navigate);
}

#[test]
fn i_enters_instrument_and_on_the_title_does_nothing() {
    let mut model = on_top();
    let voice = model.ui.node;
    model.ui.mode = Mode::Navigate;
    mode::press(&mut model, 'i');
    assert_eq!((model.ui.mode, model.ui.node), (Mode::Instrument, voice));
    mode::press_key(&mut model, Key::Up);
    mode::press(&mut model, 'i');
    assert!(!model.ui.menu.open);
    assert_eq!(model.ui.focus, Focus::Scene);
}

#[test]
fn focusing_a_node_or_the_log_takes_focus_off_the_title() {
    let mut model = on_top();
    mode::press_key(&mut model, Key::Up);
    send(&mut model, Msg::Click(Target::Node(0), read()));
    assert_ne!(model.ui.focus, Focus::Scene);
    mode::press_key(&mut model, Key::Down);
    mode::press(&mut model, 'k');
    mode::press(&mut model, 'k');
    assert_eq!(model.ui.focus, Focus::Scene);
    model.ui.diagnostics = true;
    send(&mut model, Msg::Click(Target::Log, read()));
    assert_eq!(model.ui.focus, Focus::Log);
}

/// Morph again, beside a voice the default scene does not have.
const MORPH_AND_ANOTHER: &str = r"
local keys = daw.input.keyboard({})
keys:connect(daw.instrument.morph)
keys:connect(daw.instrument({}))
return daw.scene({ input = { keys } })
";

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
    let first = Carried::first(&tui, Severity::Info);
    let mut before = mode::started(mode::DEFAULT_SCENE, false, Gating::Held, &tui, first);
    before.ui.mode = Mode::Navigate;
    // morph: the spectrograph on, the gain off
    before.ui.node = labelled(&before, Role::Instrument(0), "morph");
    mode::press(&mut before, 's');
    mode::press(&mut before, 'g');
    let morph = before.published.get(before.ui.node);
    assert_ne!(morph, tui.monitor_show.voice);
    // the output: the tuner on
    before.ui.node = labelled(&before, Role::Output, "test device");
    mode::press(&mut before, 't');
    let out = before.published.get(before.ui.node);
    assert_ne!(out, tui.monitor_show.out);

    let after = mode::started(
        MORPH_AND_ANOTHER,
        false,
        Gating::Held,
        &tui,
        before.carried(),
    );
    let at = |role, label| after.published.get(labelled(&after, role, label));
    assert_eq!(at(Role::Instrument(0), "morph"), morph);
    assert_eq!(at(Role::Output, "test device"), out);
    // the voice it did not have starts from the settings
    let other = after
        .topology
        .nodes
        .iter()
        .position(|node| matches!(node.role, Role::Instrument(_)) && node.label != "morph")
        .unwrap();
    assert_eq!(after.published.get(other), tui.monitor_show.voice);
}

#[test]
fn a_first_launch_starts_every_node_from_the_settings() {
    let tui = mode::tui();
    let first = Carried::first(&tui, Severity::Info);
    let model = mode::started(MORPH_AND_ANOTHER, false, Gating::Held, &tui, first);
    let fresh = mode::launched(MORPH_AND_ANOTHER);
    for node in 0..model.topology.nodes.len() {
        assert_eq!(model.published.get(node), fresh.published.get(node));
    }
}

#[test]
fn enter_on_a_voice_enters_instrument_as_i_does() {
    let mut model = on_top();
    let voice = model.ui.node;
    model.ui.mode = Mode::Navigate;
    mode::press_key(&mut model, Key::Enter);
    assert_eq!((model.ui.mode, model.ui.node), (Mode::Instrument, voice));
    assert!(!model.ui.menu.open);
}

#[test]
fn enter_on_the_scene_title_opens_the_menu_not_instrument() {
    let mut model = on_top();
    mode::press_key(&mut model, Key::Up);
    mode::press_key(&mut model, Key::Enter);
    assert!(model.ui.menu.open);
    assert_eq!(model.ui.mode, Mode::Navigate);
}

#[test]
fn enter_in_the_open_menu_picks_not_instrument() {
    let mut model = on_top();
    mode::press_key(&mut model, Key::Up);
    mode::press_key(&mut model, Key::Enter);
    mode::press_key(&mut model, Key::Down);
    assert!(quits(&mut model, named(Key::Enter)));
    assert_eq!(model.ui.menu.chosen, Some(1));
    assert_eq!(model.ui.mode, Mode::Navigate);
}

/// Morph and another voice, morph showing only its tuner.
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
    let first = Carried::first(&tui, Severity::Info);
    let model = mode::started(MORPH_SHOWS_ITS_TUNER, false, Gating::Held, &tui, first);
    let morph = labelled(&model, Role::Instrument(0), "morph");
    // oscilloscope, spectrograph, gain, tuner
    assert_eq!(model.published.get(morph), [false, false, false, true]);
    // the voice it does not name keeps the settings' default
    let other = model
        .topology
        .nodes
        .iter()
        .position(|node| matches!(node.role, Role::Instrument(_)) && node.label != "morph")
        .unwrap();
    assert_eq!(model.published.get(other), tui.monitor_show.voice);
}

#[test]
fn toggles_carried_across_a_switch_beat_a_scenes_show() {
    let tui = mode::tui();
    let first = Carried::first(&tui, Severity::Info);
    let mut before = mode::started(mode::DEFAULT_SCENE, false, Gating::Held, &tui, first);
    before.ui.mode = Mode::Navigate;
    before.ui.node = labelled(&before, Role::Instrument(0), "morph");
    mode::press(&mut before, 's');
    let toggled = before.published.get(before.ui.node);
    let after = mode::started(
        MORPH_SHOWS_ITS_TUNER,
        false,
        Gating::Held,
        &tui,
        before.carried(),
    );
    let morph = labelled(&after, Role::Instrument(0), "morph");
    assert_eq!(after.published.get(morph), toggled);
}

fn click(model: &mut Model, node: usize) -> Vec<Cmd> {
    send(model, Msg::Click(Target::Node(node), read()))
}

#[test]
fn a_click_on_a_voice_enters_instrument_as_select_does() {
    let mut model = on_top();
    let voice = model.ui.node;
    model.ui.mode = Mode::Navigate;
    let sum = labelled(&model, Role::Sum, "Σ");
    model.ui.node = sum;
    click(&mut model, voice);
    assert_eq!((model.ui.node, model.ui.mode), (voice, Mode::Instrument));
    assert!(!model.ui.menu.open);
}

#[test]
fn a_click_on_the_sum_only_focuses_it() {
    let mut model = on_top();
    let sum = labelled(&model, Role::Sum, "Σ");
    // from playing the voice, as any move off it does
    assert_eq!(model.ui.mode, Mode::Instrument);
    click(&mut model, sum);
    assert_eq!((model.ui.node, model.ui.mode), (sum, Mode::Navigate));
    assert!(!model.ui.menu.open);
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
    assert!(!model.ui.menu.open);
    assert_eq!(model.ui.mode, Mode::Instrument);
}
