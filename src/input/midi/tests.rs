use super::*;

fn input(device: Device, channel: Option<u8>, instruments: &[usize]) -> MidiInput {
    MidiInput {
        device,
        channel,
        instruments: instruments.to_vec(),
    }
}

fn named(name: &str) -> Device {
    Device::Named(name.to_string())
}

/// The events `message` makes over `routes`.
fn events(routes: &Routes, message: &[u8]) -> Vec<Event> {
    let mut out = Vec::new();
    routes.events(message, |event| out.push(event));
    out
}

/// One input on every channel, connected to instrument 0.
fn every_channel() -> Routes {
    Routes(vec![Route {
        channel: None,
        instruments: vec![0],
    }])
}

#[test]
fn a_note_on_plays_at_the_controllers_velocity() {
    assert_eq!(
        events(&every_channel(), &[0x90, 60, 37]),
        vec![Event::NoteOn {
            instrument: 0,
            note: 60,
            velocity: 37,
        }]
    );
}

#[test]
fn a_note_off_ends_the_note() {
    let off = Event::NoteOff {
        instrument: 0,
        note: 60,
    };
    assert_eq!(events(&every_channel(), &[0x80, 60, 64]), vec![off]);
    // velocity 0 is MIDI's note-off spelled as a note-on
    assert_eq!(events(&every_channel(), &[0x90, 60, 0]), vec![off]);
}

#[test]
fn a_channel_takes_only_its_own_notes() {
    let routes = Routes(vec![
        Route {
            channel: Some(10),
            instruments: vec![1],
        },
        Route {
            channel: Some(1),
            instruments: vec![0],
        },
    ]);
    let on = |instrument| Event::NoteOn {
        instrument,
        note: 36,
        velocity: 100,
    };
    assert_eq!(events(&routes, &[0x99, 36, 100]), vec![on(1)]);
    assert_eq!(events(&routes, &[0x90, 36, 100]), vec![on(0)]);
    assert_eq!(events(&routes, &[0x92, 36, 100]), vec![]);
}

#[test]
fn each_connected_instrument_plays_the_note() {
    let routes = Routes(vec![Route {
        channel: None,
        instruments: vec![2, 0],
    }]);
    let off = |instrument| Event::NoteOff {
        instrument,
        note: 60,
    };
    assert_eq!(events(&routes, &[0x8F, 60, 0]), vec![off(2), off(0)]);
}

#[test]
fn other_messages_play_nothing() {
    for message in [
        &[0xFE][..],         // active sensing
        &[0xF8],             // clock
        &[0xB0, 123, 0],     // all notes off, not yet handled
        &[0xE0, 0, 64],      // pitch bend
        &[0xC0, 5],          // program change
        &[0x90, 60],         // cut short
        &[0x90, 0x80, 100],  // a status byte where a note should be
        &[0x90, 60, 100, 0], // too long
    ] {
        assert_eq!(events(&every_channel(), message), vec![], "{message:02X?}");
    }
}

#[test]
fn auto_skips_pass_through_ports() {
    let names = [
        "Midi Through:Midi Through Port-0 14:0",
        "Launchkey Mini:Launchkey Mini MIDI 1 20:0",
    ];
    assert_eq!(pick(&names, &Device::Auto), [1]);
    assert!(pick(&names[..1], &Device::Auto).is_empty());
    assert!(pick::<&str>(&[], &Device::Auto).is_empty());
}

#[test]
fn a_name_picks_every_port_holding_it() {
    let names = [
        "Midi Through:Midi Through Port-0 14:0",
        "Launchkey Mini:Launchkey Mini MIDI 1 20:0",
        "Launchkey Mini:Launchkey Mini MIDI 2 20:1",
        "Arturia KeyStep 32:Arturia KeyStep 32 MIDI 1 24:0",
    ];
    assert_eq!(pick(&names, &named("Arturia KeyStep 32")), [3]);
    assert_eq!(pick(&names, &named("Launchkey Mini")), [1, 2]);
    assert_eq!(pick(&names, &named("MIDI 2")), [2]);
    assert!(pick(&names, &named("Keystep")).is_empty());
    assert_eq!(pick(&names, &Device::Auto), [1, 2, 3]);
}

/// Ports as CoreMIDI lists them: no client prefix or ids.
const MACOS: [&str; 5] = [
    "IAC Driver Bus 1",
    "Network Session 1",
    "MIDI IN",
    "KeyStep 32",
    "minilogue SOUND",
];

#[test]
fn auto_opens_every_port_but_pass_throughs_on_macos() {
    assert_eq!(pick(&MACOS, &Device::Auto), [2, 3, 4]);
    assert!(pick(&MACOS[..2], &Device::Auto).is_empty());
    assert_eq!(pick(&MACOS, &named("KeyStep")), [3]);
    assert_eq!(pick(&MACOS, &named("IAC")), [0]);
}

#[test]
fn auto_names_how_many_ports_it_listens_on() {
    let names = Ok(MACOS.iter().map(ToString::to_string).collect());
    let plan = Plan::new(names, &[input(Device::Auto, None, &[0])]);
    assert_eq!(plan.ports.len(), 3);
    assert_eq!(
        plan.statuses(&[Ok(()), Err("busy".to_string()), Ok(())]),
        vec![Status::Ports(2)]
    );
    assert_eq!(Status::Ports(2).to_string(), "midi 2 ports");
    assert_eq!(
        plan.statuses(&[Err("busy".to_string()), Ok(()), Err("busy".to_string())]),
        vec![Status::Open("KeyStep 32".to_string())]
    );
}

fn names() -> Result<Vec<String>, String> {
    Ok(vec![
        "Midi Through:Midi Through Port-0 14:0".to_string(),
        "KeyStep:KeyStep MIDI 1 20:0".to_string(),
    ])
}

#[test]
fn inputs_on_one_device_share_one_port() {
    let plan = Plan::new(
        names(),
        &[
            input(Device::Auto, Some(2), &[0]),
            input(named("KeyStep"), Some(10), &[1]),
        ],
    );
    assert_eq!(
        plan.ports,
        vec![Port {
            name: "KeyStep:KeyStep MIDI 1 20:0".to_string(),
            routes: Routes(vec![
                Route {
                    channel: Some(2),
                    instruments: vec![0],
                },
                Route {
                    channel: Some(10),
                    instruments: vec![1],
                },
            ]),
        }]
    );
    assert_eq!(
        plan.statuses(&[Ok(())]),
        vec![Status::Open("KeyStep".to_string())]
    );
}

#[test]
fn auto_finding_no_controller_says_nothing() {
    let only_through = Ok(vec!["Midi Through:Midi Through Port-0 14:0".to_string()]);
    let plan = Plan::new(only_through, &[input(Device::Auto, None, &[0])]);
    assert_eq!(plan.ports, vec![]);
    assert_eq!(plan.statuses(&[]), vec![]);
}

#[test]
fn a_device_not_found_opens_nothing_and_says_so() {
    let plan = Plan::new(
        names(),
        &[
            input(named("Launchkey"), None, &[0]),
            input(named("KeyStep"), None, &[0]),
        ],
    );
    assert_eq!(plan.ports.len(), 1);
    let statuses = plan.statuses(&[Err("busy".to_string())]);
    assert_eq!(
        statuses.iter().map(ToString::to_string).collect::<Vec<_>>(),
        ["midi: Launchkey not found", "midi: busy"]
    );
}

#[test]
fn no_midi_system_opens_nothing() {
    let plan = Plan::new(
        Err("no ALSA".to_string()),
        &[input(Device::Auto, None, &[0])],
    );
    assert_eq!(plan.ports, vec![]);
    assert_eq!(
        plan.statuses(&[]),
        vec![Status::Failed("no ALSA".to_string())]
    );
}

#[test]
fn a_device_is_named_without_alsas_port_and_ids() {
    let device = |name| super::device(name);
    assert_eq!(
        device("Arturia KeyStep 32:Arturia KeyStep 32 MIDI 1 20:0").as_deref(),
        Some("Arturia KeyStep 32")
    );
    // CoreMIDI and WinMM names carry no ids, so are kept whole
    assert_eq!(device("KeyStep 32").as_deref(), Some("KeyStep 32"));
    assert_eq!(device("Midi Through:Midi Through Port-0 14:0"), None);
}

/// A Korg minilogue: its notes arrive on the second port only.
fn minilogue() -> Result<Vec<String>, String> {
    Ok(vec![
        "Midi Through:Midi Through Port-0 14:0".to_string(),
        "minilogue:minilogue _ MIDI OUT 20:0".to_string(),
        "minilogue:minilogue _ SOUND 20:1".to_string(),
    ])
}

#[test]
fn a_device_opens_every_port_it_has() {
    for (device, status) in [
        (Device::Auto, Status::Ports(2)),
        (named("minilogue"), Status::Open("minilogue".to_string())),
    ] {
        let plan = Plan::new(minilogue(), &[input(device.clone(), None, &[0])]);
        let ports: Vec<&str> = plan.ports.iter().map(|port| port.name.as_str()).collect();
        assert_eq!(
            ports,
            [
                "minilogue:minilogue _ MIDI OUT 20:0",
                "minilogue:minilogue _ SOUND 20:1"
            ],
            "{device:?}"
        );
        assert_eq!(
            events(&plan.ports[1].routes, &[0x90, 60, 100]),
            vec![Event::NoteOn {
                instrument: 0,
                note: 60,
                velocity: 100,
            }]
        );
        assert_eq!(plan.statuses(&[Ok(()), Ok(())]), vec![status]);
    }
}

#[test]
fn each_status_logs_at_input_midi_with_its_data() {
    use crate::input::Event;
    use crate::log::Log;
    use crate::spec::Severity::{Info, Warn};
    let cases = [
        (
            Status::Open("KeyStep".to_string()),
            Info,
            ("device", "KeyStep"),
        ),
        (Status::Ports(3), Info, ("ports", "3")),
        (
            Status::NotFound("pads".to_string()),
            Warn,
            ("device", "pads"),
        ),
        (Status::Failed("busy".to_string()), Warn, ("error", "busy")),
    ];
    for (status, severity, (key, value)) in cases {
        let traced = crate::log::traced(|| Event::Midi(status.clone()).log());
        assert_eq!(traced.len(), 1, "{status:?}");
        assert_eq!(traced[0].target, "input.midi", "{status:?}");
        assert_eq!(traced[0].severity, severity, "{status:?}");
        assert_eq!(traced[0].field(key), Some(value), "{status:?}");
    }
}

#[test]
fn a_note_names_its_input_and_instrument() {
    use crate::input::{note, Event, Source};
    use std::sync::Arc;
    let labels: [Arc<str>; 1] = [Arc::from("lead")];
    let keystep = Source::Midi(Arc::from("KeyStep"));
    let on = crate::spec::Event::NoteOn {
        instrument: 0,
        note: 60,
        velocity: 90,
    };
    let events: Vec<Event> = crate::log::captured(|| note(&on, &labels, &keystep));
    assert_eq!(
        events,
        [Event::NoteOn {
            source: keystep,
            instrument: Some(Arc::from("lead")),
            note: 60,
            velocity: 90,
        }]
    );
}
