//! A click on anything that names a key does what that key does.

use super::mode::{launched, press, press_key, DEFAULT_SCENE};
use super::*;
use crate::graph::{Monitor, Role};
use crate::input::keyboard::Action;

/// The view's state, each node's monitors, what it asked to play, and
/// whether it quit.
fn after(model: &mut Model, msg: Msg) -> (Ui, Vec<[bool; Monitor::COUNT]>, Vec<Cmd>, bool) {
    let mut cmds = Vec::new();
    let flow = model.update(msg, &mut Vec::new(), &mut cmds);
    let shown = (0..model.topology.nodes.len())
        .map(|node| model.shown.get(node))
        .collect();
    (model.ui, shown, cmds, flow.is_break())
}

fn click(target: Target) -> Msg {
    Msg::Click(target, read())
}

fn first(keys: &[Key]) -> Msg {
    named(keys[0])
}

/// One for the key, one for the click.
fn twins(set: impl Fn(&mut Model)) -> (Model, Model) {
    let (mut a, mut b) = (launched(DEFAULT_SCENE), launched(DEFAULT_SCENE));
    set(&mut a);
    set(&mut b);
    (a, b)
}

fn navigating(model: &mut Model) {
    press_key(model, Key::Esc);
    assert_eq!(model.ui.mode, Mode::Navigate);
}

fn on(model: &mut Model, role: Role) {
    let node = model
        .topology
        .nodes
        .iter()
        .position(|node| node.role == role)
        .unwrap();
    model.ui.node = node;
}

#[test]
fn a_click_on_a_word_does_what_its_key_does() {
    type Pick = fn(&crate::spec::Navigate) -> &[Key];
    let cases: [(Action, Pick); 6] = [
        (Action::Zoom, |n| &n.zoom),
        (Action::Diagnostics, |n| &n.diagnostics),
        (Action::Verbosity, |n| &n.verbosity),
        (Action::Toggle(Monitor::Oscilloscope), |n| &n.oscilloscope),
        (Action::Toggle(Monitor::Peak), |n| &n.peak),
        (Action::Toggle(Monitor::Tuner), |n| &n.tuner),
    ];
    for (action, keys) in cases {
        let (mut by_key, mut by_click) = twins(navigating);
        let key = first(keys(&by_key.keyboard.keymap().navigate));
        let want = after(&mut by_key, key);
        assert_eq!(
            after(&mut by_click, click(Target::Word(action))),
            want,
            "{action:?}"
        );
        let key = first(keys(&by_key.keyboard.keymap().navigate));
        let want = after(&mut by_key, key);
        assert_eq!(
            after(&mut by_click, click(Target::Word(action))),
            want,
            "{action:?}"
        );
    }
}

#[test]
fn a_click_on_zoom_toggles_it_in_either_mode() {
    for mode in [Mode::Navigate, Mode::Instrument] {
        let mut model = launched(DEFAULT_SCENE);
        model.ui.mode = mode;
        let (ui, ..) = after(&mut model, click(Target::Word(Action::Zoom)));
        assert_eq!((ui.zoomed, ui.mode), (true, mode));
        let (ui, ..) = after(&mut model, click(Target::Word(Action::Zoom)));
        assert_eq!((ui.zoomed, ui.mode), (false, mode));
    }
}

#[test]
fn the_mode_enters_instrument_as_i_does_on_a_voice() {
    let (mut by_key, mut by_click) = twins(navigating);
    let key = first(&by_key.keyboard.keymap().navigate.instrument);
    let want = after(&mut by_key, key);
    assert_eq!(want.0.mode, Mode::Instrument);
    assert_eq!(after(&mut by_click, click(Target::Mode)), want);
}

#[test]
fn the_mode_leaves_instrument_as_esc_does_ending_held_notes() {
    let (mut by_key, mut by_click) = twins(|model| {
        press(model, 'a');
        model.ui.zoomed = true;
    });
    let key = first(&by_key.keyboard.keymap().stop);
    let want = after(&mut by_key, key);
    assert_eq!((want.0.mode, want.0.zoomed), (Mode::Navigate, false));
    assert!(!want.2.is_empty(), "the held note ends");
    assert_eq!(after(&mut by_click, click(Target::Mode)), want);
}

#[test]
fn the_mode_does_nothing_off_a_voice_or_on_the_title() {
    for set in [
        |model: &mut Model| {
            navigating(model);
            on(model, Role::Output);
        },
        |model: &mut Model| {
            navigating(model);
            model.ui.focus = Focus::Scene;
        },
    ] {
        let mut model = launched(DEFAULT_SCENE);
        set(&mut model);
        let before = model.ui;
        let (ui, _, cmds, quit) = after(&mut model, click(Target::Mode));
        assert_eq!((ui, cmds, quit), (before, vec![], false));
    }
}

#[test]
fn a_count_opens_the_log_at_its_level() {
    for severity in [Severity::Warn, Severity::Error] {
        let mut model = launched(DEFAULT_SCENE);
        model.ui.diagnostics = false;
        let (ui, ..) = after(&mut model, click(Target::Count(severity)));
        assert!(ui.diagnostics, "{severity:?}");
        assert_eq!(ui.focus, Focus::Log, "{severity:?}");
        assert_eq!(ui.verbosity, severity);
        // the log takes focus from INSTRUMENT, as a click on it does
        assert_eq!(ui.mode, Mode::Navigate);
    }
}

#[test]
fn the_prompts_answers_answer_it() {
    let mut model = launched(DEFAULT_SCENE);
    model.ui.overlay = Overlay::Asking;
    let (ui, _, cmds, quit) = after(&mut model, click(Target::Answer(false)));
    assert_eq!((ui.overlay, cmds, quit), (Overlay::None, vec![], false));
    model.ui.overlay = Overlay::Asking;
    assert!(after(&mut model, click(Target::Answer(true))).3);
}

#[test]
fn under_help_or_the_prompt_only_its_answers_act() {
    let targets = [
        Target::Word(Action::Zoom),
        Target::Word(Action::Diagnostics),
        Target::Word(Action::Toggle(Monitor::Peak)),
        Target::Count(Severity::Error),
        Target::Mode,
        Target::Bar,
        Target::Node(0),
        Target::Log,
    ];
    for overlay in [Overlay::Help, Overlay::Asking] {
        for target in targets {
            let mut model = launched(DEFAULT_SCENE);
            model.ui.overlay = overlay;
            let before = (
                model.ui,
                (0..model.topology.nodes.len())
                    .map(|n| model.shown.get(n))
                    .collect::<Vec<_>>(),
            );
            let (ui, shown, cmds, quit) = after(&mut model, click(target));
            assert_eq!(
                ((ui, shown), cmds, quit),
                (before, vec![], false),
                "{overlay:?} {target:?}"
            );
        }
    }
    let mut model = launched(DEFAULT_SCENE);
    model.ui.overlay = Overlay::Help;
    let (ui, _, _, quit) = after(&mut model, click(Target::Answer(true)));
    assert_eq!((ui.overlay, quit), (Overlay::Help, false));
}

#[test]
fn the_menu_decides_what_a_click_does_while_it_is_open() {
    let mut model = model();
    after(&mut model, click(Target::Bar));
    assert_eq!(model.ui.overlay, Overlay::Menu);
    after(&mut model, click(Target::Bar));
    assert_eq!(model.ui.overlay, Overlay::None);
    // off its entries it stays; anywhere off it, it shuts and nothing
    // under it acts
    after(&mut model, click(Target::Bar));
    after(&mut model, click(Target::Menu));
    assert_eq!(model.ui.overlay, Overlay::Menu);
    let before = model.ui.node;
    after(&mut model, click(Target::Word(Action::Zoom)));
    assert_eq!(
        (model.ui.overlay, model.ui.zoomed, model.ui.node),
        (Overlay::None, false, before)
    );
    after(&mut model, click(Target::Bar));
    assert!(after(&mut model, click(Target::Scene(2))).3);
    assert_eq!(model.ui.menu.chosen, Some(2));
    let mut model = super::model();
    after(&mut model, click(Target::Scene(2)));
    assert_eq!(model.ui.menu.chosen, None);
}

#[test]
fn a_click_on_help_does_what_its_key_does() {
    for mode in [Mode::Navigate, Mode::Instrument] {
        let (mut by_key, mut by_click) = twins(|model| model.ui.mode = mode);
        let key = first(&by_key.keyboard.keymap().help);
        let want = after(&mut by_key, key);
        assert_eq!(want.0.overlay, Overlay::Help);
        assert_eq!(after(&mut by_click, click(Target::Help)), want, "{mode:?}");
    }
}

#[test]
fn help_closes_on_stop_on_its_own_hints_or_off_its_box() {
    for msg in [named(Key::Esc), click(Target::Help), click(Target::Off)] {
        let mut model = launched(DEFAULT_SCENE);
        model.ui.overlay = Overlay::Help;
        let (ui, _, _, quit) = after(&mut model, msg);
        assert_eq!((ui.overlay, quit), (Overlay::None, false), "{msg:?}");
    }
    // a click inside the box off its hint stays dropped
    let mut model = launched(DEFAULT_SCENE);
    model.ui.overlay = Overlay::Help;
    let (ui, _, _, _) = after(&mut model, click(Target::Blank));
    assert_eq!(ui.overlay, Overlay::Help);
}

#[test]
fn select_off_a_playable_voice_posts_what_instrument_posts() {
    for role in [Role::Sum, Role::Output] {
        let (mut by_i, mut by_select) = twins(|model| {
            navigating(model);
            on(model, role);
        });
        let instrument = first(&by_i.keyboard.keymap().navigate.instrument);
        let select = first(&by_select.keyboard.keymap().navigate.select);
        let want = after(&mut by_i, instrument).0.notice;
        assert!(want.is_some());
        assert_eq!(after(&mut by_select, select).0.notice, want, "{role:?}");
    }
}
