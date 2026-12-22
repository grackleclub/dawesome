use super::mode::{launched, press, started, tui, DEFAULT_SCENE};
use super::*;
use crate::graph::Role;

/// The default scene with audio in, in `NAVIGATE` on the first `role`.
fn on(role: Role) -> Model {
    let tui = tui();
    let mut model = started(
        DEFAULT_SCENE,
        true,
        Gating::Held,
        &tui,
        Persisted::first(&tui, Severity::Info),
    );
    model.ui.mode = Mode::Navigate;
    model.ui.node = node(&model, role);
    model
}

fn muted(model: &Model) -> Vec<bool> {
    let mut muted = Vec::new();
    model.shown.read_muted(&mut muted);
    muted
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
    for (node, muted) in model.topology.nodes.iter().zip(muted(&model)) {
        assert_eq!(muted, node.role == Role::Through, "{:?}", node.role);
    }
}

#[test]
fn mute_toggles_a_voice_the_mic_and_out() {
    for role in [Role::Instrument(0), Role::Through, Role::Output] {
        let mut model = on(role);
        let at = model.ui.node;
        let before = model.shown.muted(at);
        press(&mut model, 'm');
        assert_eq!(model.shown.muted(at), !before, "{role:?}");
        press(&mut model, 'm');
        assert_eq!(model.shown.muted(at), before, "{role:?}");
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
        let before = muted(&model);
        let cmds = press(&mut model, 'm');
        assert_eq!(muted(&model), before, "{role:?}");
        assert!(cmds.is_empty(), "{role:?}");
    }
}

#[test]
fn mute_is_a_note_in_instrument() {
    let mut model = launched(DEFAULT_SCENE);
    assert_eq!(model.ui.mode, Mode::Instrument);
    let cmds = press(&mut model, 'm');
    assert!(!model.shown.muted(model.ui.node));
    assert!(matches!(cmds[..], [Cmd::Play(Event::NoteOn { .. }, _)]));
}

#[test]
fn muting_a_voice_silences_it_and_unmuting_sends_nothing() {
    let mut model = on(Role::Instrument(0));
    let cmds = press(&mut model, 'm');
    assert!(matches!(
        cmds[..],
        [Cmd::Play(Event::AllSoundOff { instrument: 0 }, _)]
    ));
    assert!(press(&mut model, 'm').is_empty());
}

#[test]
fn a_muted_voice_drops_note_on_from_every_ring_and_passes_note_off() {
    let mut model = on(Role::Instrument(0));
    press(&mut model, 'm');
    let (tx, mut rx) = rtrb::RingBuffer::new(16);
    let (mut stamps, _, _) = audio::timing(1, 16, 1);
    let mut ring = Ring {
        tx,
        stamps: stamps.remove(0),
        stats: Arc::new(Stats::default()),
        faults: Faults::new(1).ring(),
        labels: Arc::from(["morph".to_string()]),
        from: input::Source::Midi("pads".to_string()),
        mutes: model.mutes.clone(),
    };
    let on = Event::NoteOn {
        instrument: 0,
        note: 60,
        velocity: 100,
        root: None,
    };
    let off = Event::NoteOff {
        instrument: 0,
        note: 60,
    };
    let origin = Origin::Midi { read: read() };
    ring.play(on, origin);
    ring.play(off, origin);
    assert_eq!(rx.pop(), Ok(off));
    assert!(rx.pop().is_err());

    press(&mut model, 'm');
    ring.play(on, origin);
    assert_eq!(rx.pop(), Ok(on));
}

#[test]
fn muting_out_sets_the_flag_the_callback_reads() {
    let mut model = on(Role::Output);
    let flag = model.mutes.out();
    let cmds = press(&mut model, 'm');
    assert!(cmds.is_empty());
    assert!(flag.load(std::sync::atomic::Ordering::Relaxed));
    press(&mut model, 'm');
    assert!(!flag.load(std::sync::atomic::Ordering::Relaxed));
}

#[test]
fn the_mic_warns_that_mute_and_unmute_are_not_implemented() {
    use crate::log::capture::captured;
    use crate::spec::Severity;

    let mut model = on(Role::Through);
    for muted in ["false", "true"] {
        let events = captured(|| {
            press(&mut model, 'm');
        });
        let warned: Vec<_> = events
            .iter()
            .filter(|event| event.target == "input.audio")
            .map(|event| (event.severity, event.field("muted")))
            .collect();
        assert_eq!(warned, [(Severity::Warn, Some(muted))]);
    }
}

#[test]
fn mute_does_nothing_while_the_title_or_the_log_has_focus() {
    for focus in [Focus::Scene, Focus::Log] {
        let mut model = on(Role::Instrument(0));
        model.ui.focus = focus;
        let before = muted(&model);
        let cmds = press(&mut model, 'm');
        assert_eq!(muted(&model), before, "{focus:?}");
        assert!(cmds.is_empty(), "{focus:?}");
    }
}
