//! The scene menu: opened by the layout's `scene` key, moved by its
//! `menu_up` and `menu_down`, picked from by `menu_pick`, and shut by
//! `menu_close` or `scene` again.

use std::path::Path;

use super::*;

/// `model()` with its menu keys rebound away from `j`, `k` and the arrows:
/// `p` up, `n` down, enter picks, esc closes.
fn rebound() -> Model {
    let mut model = model();
    let mut keymap = model.keyboard.keymap().clone();
    keymap.normal.left = vec![Key::Char('h')];
    keymap.menu_up = vec![Key::Char('p')];
    keymap.menu_down = vec![Key::Char('n')];
    keymap.menu_pick = vec![Key::Enter];
    keymap.menu_close = vec![Key::Esc];
    // stop's key too, which the open menu takes whole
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
    assert!(send(&mut model, key('s', true)).is_empty());
    assert!(model.glance().menu.open);
    model
}

fn plays(cmds: &[Cmd]) -> bool {
    cmds.iter()
        .any(|cmd| matches!(cmd, Cmd::Play(Event::NoteOn { .. }, _)))
}

#[test]
fn the_layouts_menu_up_and_down_move_the_cursor() {
    let mut model = opened();
    assert_eq!(model.menu.cursor, 0);
    send(&mut model, key('n', false));
    send(&mut model, key('n', false));
    send(&mut model, key('p', false));
    assert_eq!(model.menu.cursor, 1);
    // the keys they were rebound away from move nothing
    for msg in [named(Key::Down), key('j', false), key('k', false)] {
        send(&mut model, msg);
    }
    assert_eq!(model.menu.cursor, 1);
    // nor did the log scroll under it
    assert_eq!(model.scroll, Scroll::default());
}

#[test]
fn a_held_move_keeps_moving() {
    let mut model = opened();
    send(&mut model, stroke(Key::Char('n'), Kind::Repeat));
    send(&mut model, stroke(Key::Char('n'), Kind::Repeat));
    assert_eq!(model.menu.cursor, 2);
}

#[test]
fn menu_pick_picks_the_scene_under_the_cursor() {
    let mut model = opened();
    send(&mut model, key('n', false));
    assert!(quits(&mut model, named(Key::Enter)));
    assert_eq!(model.menu.chosen, Some(1));
    assert!(!model.menu.open);
}

#[test]
fn the_menu_cursor_stops_at_either_end() {
    let mut model = opened();
    send(&mut model, key('p', false));
    assert_eq!(model.menu.cursor, 0);
    for _ in 0..5 {
        send(&mut model, key('n', false));
    }
    assert_eq!(model.menu.cursor, 2);
}

#[test]
fn the_playing_scene_chosen_again_only_shuts_the_menu() {
    let mut model = opened();
    assert!(!quits(&mut model, named(Key::Enter)));
    assert_eq!(model.menu.chosen, None);
    assert!(!model.menu.open);
}

#[test]
fn menu_close_or_the_scene_key_shuts_it() {
    let mut model = opened();
    send(&mut model, named(Key::Esc));
    assert!(!model.menu.open);
    assert_eq!(model.menu.chosen, None);
    send(&mut model, key('s', true));
    send(&mut model, key('s', true));
    assert!(!model.menu.open);
}

#[test]
fn quit_now_still_quits_from_the_open_menu() {
    let mut model = opened();
    assert!(quits(&mut model, key('c', true)));
    assert_eq!(model.menu.chosen, None);
}

#[test]
fn the_open_menu_takes_presses_whole_in_either_mode() {
    for mode in [Mode::Instrument, Mode::Normal] {
        let mut model = opened();
        model.mode = mode;
        assert!(send(&mut model, key('a', false)).is_empty(), "{mode:?}");
        // a NORMAL key does nothing behind it either
        let focus = model.focus;
        send(&mut model, key('h', false));
        assert_eq!(model.focus, focus, "{mode:?}");
        assert!(model.menu.open, "{mode:?}");
    }
}

#[test]
fn note_keys_play_again_once_it_shuts() {
    let mut model = opened();
    assert_eq!(model.mode, Mode::Instrument);
    send(&mut model, named(Key::Esc));
    // the menu closed; stop, on the same key, did not act
    assert_eq!(model.mode, Mode::Instrument);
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
    send(&mut model, key('s', true));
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
    model.menu = Menu::default();
    send(&mut model, key('s', true));
    assert!(!model.menu.open);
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
        Severity::Info,
    );
    // left as the player had it
    before.verbosity = Severity::Warn;
    before.maximized = true;
    before.mode = Mode::Normal;
    before.focus = before.topology.nodes.len() - 1;
    // the model `Session::switch` opens the chosen scene with
    let after = mode::started(TWO_VOICES, false, Gating::Held, &tui, before.verbosity);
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
    assert_eq!(after.shown.len(), nodes);
    let mut published = Vec::new();
    after.published.read(&mut published);
    assert_eq!(published.len(), nodes);
    // the second voice on a line of its own
    let lines: Vec<usize> = (0..nodes).map(|node| after.grid.line(node)).collect();
    assert_eq!(lines.iter().max(), Some(&1));
    // launched afresh, on the new scene's first voice
    assert_eq!((after.mode, after.maximized), (Mode::Instrument, false));
    assert_eq!(after.topology.nodes[after.focus].role, Role::Instrument(0));
    // the log stays up at the level it was shown at
    assert_eq!(after.verbosity, Severity::Warn);
}
