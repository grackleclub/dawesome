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
fn input_audio_starts_muted_and_nothing_else_does() {
    let model = on(Role::Sum);
    for (node, muted) in model.topology.nodes.iter().zip(muted(&model)) {
        assert_eq!(muted, node.role == Role::AudioIn, "{:?}", node.role);
    }
}

#[test]
fn mute_toggles_a_voice_and_out() {
    for role in [Role::Instrument(0), Role::Output] {
        let mut model = on(role);
        let at = model.ui.node;
        press(&mut model, 'm');
        assert!(model.shown.muted(at), "{role:?}");
        press(&mut model, 'm');
        assert!(!model.shown.muted(at), "{role:?}");
    }
}

#[test]
fn mute_does_nothing_on_a_node_without_a_tap_in_and_out() {
    for role in [Role::Keyboard, Role::Midi, Role::Sum, Role::Filter] {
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
fn muting_a_voice_sets_the_flag_the_callback_reads_and_plays_nothing() {
    let mut model = on(Role::Instrument(0));
    let flag = model.mutes.voices().remove(0);
    assert!(press(&mut model, 'm').is_empty());
    assert!(flag.load(std::sync::atomic::Ordering::Relaxed));
    assert!(press(&mut model, 'm').is_empty());
    assert!(!flag.load(std::sync::atomic::Ordering::Relaxed));
}

#[test]
fn a_muted_voice_still_takes_note_ons_from_its_rings() {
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
    };
    let on = Event::NoteOn {
        instrument: 0,
        note: 60,
        velocity: 100,
        root: None,
    };
    ring.play(on, Origin::Midi { read: read() });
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
fn input_audio_stays_muted_and_warns_it_cannot_be_routed() {
    use crate::log::capture::captured;

    let mut model = on(Role::AudioIn);
    let at = model.ui.node;
    for _ in 0..2 {
        let events = captured(|| {
            assert!(press(&mut model, 'm').is_empty());
        });
        assert!(model.shown.muted(at));
        let warned: Vec<_> = events
            .iter()
            .filter(|event| event.target == "input.audio")
            .map(|event| (event.severity, event.field("muted"), event.field("routed")))
            .collect();
        assert_eq!(
            warned,
            [
                (Severity::Warn, Some("true"), None),
                (Severity::Warn, None, Some("false")),
            ]
        );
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

/// A muted voice, back in `NAVIGATE` on it, doing `on_muted` on entry.
fn muted_voice(on_muted: OnMuted) -> Model {
    let mut model = on(Role::Instrument(0));
    press(&mut model, 'm');
    assert!(model.shown.muted(model.ui.node));
    model.on_muted = on_muted;
    model
}

/// Severity and voice of each `instrument` event `emit` raises.
fn entered(emit: impl FnOnce()) -> Vec<(Severity, Option<String>)> {
    crate::log::capture::captured(emit)
        .iter()
        .filter(|event| event.target == "instrument")
        .map(|event| (event.severity, event.field("voice").map(str::to_string)))
        .collect()
}

#[test]
fn entering_a_muted_voice_warns_once_and_keeps_it_muted() {
    let mut model = muted_voice(OnMuted::Warn);
    let at = model.ui.node;
    let label = model.topology.nodes[at].label.clone();
    let events = entered(|| {
        press(&mut model, 'i');
    });
    assert_eq!(model.ui.mode, Mode::Instrument);
    assert!(model.shown.muted(at));
    assert!(model.mutes.voices()[0].load(std::sync::atomic::Ordering::Relaxed));
    assert_eq!(events, [(Severity::Warn, Some(label))]);
    // a note, or entering again where it already plays, warns no more
    let again = entered(|| {
        press(&mut model, 'a');
        press(&mut model, 'i');
    });
    assert_eq!(again, []);
}

#[test]
fn entering_a_muted_voice_unmutes_it_when_auto() {
    let mut model = muted_voice(OnMuted::Unmute);
    let at = model.ui.node;
    let label = model.topology.nodes[at].label.clone();
    let events = entered(|| {
        press(&mut model, 'i');
    });
    assert_eq!(model.ui.mode, Mode::Instrument);
    assert!(!model.shown.muted(at));
    assert!(!model.mutes.voices()[0].load(std::sync::atomic::Ordering::Relaxed));
    assert_eq!(events, [(Severity::Info, Some(label))]);
}

#[test]
fn entering_a_muted_voice_says_nothing_with_both_off() {
    let mut model = muted_voice(OnMuted::Nothing);
    let at = model.ui.node;
    let events = entered(|| {
        press(&mut model, 'i');
    });
    assert_eq!(model.ui.mode, Mode::Instrument);
    assert!(model.shown.muted(at));
    assert_eq!(events, []);
}

#[test]
fn entering_an_unmuted_voice_says_nothing() {
    let mut model = on(Role::Instrument(0));
    let events = entered(|| {
        press(&mut model, 'i');
    });
    assert_eq!(model.ui.mode, Mode::Instrument);
    assert_eq!(events, []);
}

#[test]
fn the_settings_choose_what_entering_a_muted_voice_does() {
    assert_eq!(OnMuted::new(true, true), OnMuted::Unmute);
    assert_eq!(OnMuted::new(true, false), OnMuted::Unmute);
    assert_eq!(OnMuted::new(false, true), OnMuted::Warn);
    assert_eq!(OnMuted::new(false, false), OnMuted::Nothing);
    for (auto, warn) in [(true, true), (true, false), (false, true), (false, false)] {
        let mut tui = tui();
        tui.unmute_auto = auto;
        tui.unmute_warn = warn;
        let model = started(
            DEFAULT_SCENE,
            true,
            Gating::Held,
            &tui,
            Persisted::first(&tui, Severity::Info),
        );
        assert_eq!(model.on_muted, OnMuted::new(auto, warn), "{auto} {warn}");
    }
}

#[test]
fn enter_and_a_click_on_a_muted_voice_warn_as_i_does() {
    let enter = |model: &mut Model| {
        super::mode::press_key(model, Key::Enter);
    };
    // a click on the keyboard, which plays the voice
    let click = |model: &mut Model| {
        let keyboard = node(model, Role::Keyboard);
        let flow = model.update(
            Msg::Click(Target::Node(keyboard), read()),
            &mut Vec::new(),
            &mut Vec::new(),
        );
        assert!(flow.is_continue());
    };
    for enters in [enter, click] {
        let mut model = muted_voice(OnMuted::Warn);
        let voice = model.ui.node;
        let events = entered(|| enters(&mut model));
        assert_eq!(model.ui.mode, Mode::Instrument);
        assert!(model.shown.muted(voice));
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].0, Severity::Warn);
    }
}
