use super::mode::{launched, press, started, tui, DEFAULT_SCENE};
use super::*;
use crate::tree::Role;

/// The default scene, with the audio input heard through, in `NAVIGATE`
/// on the first node of `role`.
fn on(role: Role) -> Model {
    let tui = tui();
    let mut model = started(
        DEFAULT_SCENE,
        true,
        Gating::Held,
        &tui,
        Carried::first(&tui, Severity::Info),
    );
    model.mode = Mode::Navigate;
    model.focus = node(&model, role);
    model
}

fn node(model: &Model, role: Role) -> usize {
    model
        .topology
        .nodes
        .iter()
        .position(|node| node.role == role)
        .expect("the scene has the node")
}

#[test]
fn the_mic_starts_muted_and_nothing_else_does() {
    let model = on(Role::Sum);
    for (node, &muted) in model.topology.nodes.iter().zip(&model.muted) {
        assert_eq!(muted, node.role == Role::Through, "{:?}", node.role);
    }
}

#[test]
fn mute_toggles_a_voice_the_mic_and_out() {
    for role in [Role::Instrument(0), Role::Through, Role::Output] {
        let mut model = on(role);
        let at = model.focus;
        let before = model.muted[at];
        press(&mut model, 'm');
        assert_eq!(model.muted[at], !before, "{role:?}");
        press(&mut model, 'm');
        assert_eq!(model.muted[at], before, "{role:?}");
    }
}

#[test]
fn mute_does_nothing_on_a_node_without_a_tap_in_and_out() {
    for role in [
        Role::Keyboard,
        Role::Midi,
        Role::Mic,
        Role::Sum,
        Role::Filter,
    ] {
        let mut model = on(role);
        let before = model.muted.clone();
        let cmds = press(&mut model, 'm');
        assert_eq!(model.muted, before, "{role:?}");
        assert!(cmds.is_empty(), "{role:?}");
    }
}

#[test]
fn mute_is_a_note_in_instrument() {
    let mut model = launched(DEFAULT_SCENE);
    assert_eq!(model.mode, Mode::Instrument);
    let cmds = press(&mut model, 'm');
    assert!(!model.muted[model.focus]);
    assert!(matches!(cmds[..], [Cmd::Play(Event::NoteOn { .. }, _)]));
}
