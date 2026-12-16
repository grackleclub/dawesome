//! A scene's MIDI input played through a virtual port the test makes.
//! Ignored by `cargo test`, since not every system can make one;
//! `mise run test:midi` runs them where it can.

use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::*;
use crate::script::load_source;

const WAIT: Duration = Duration::from_secs(2);

/// A virtual output port, listed while it lives.
struct Virtual {
    name: String,
    out: midir::MidiOutputConnection,
}

impl Virtual {
    fn send(&mut self, message: &[u8]) {
        self.out.send(message).expect("send to the virtual port");
    }
}

/// Unique to this process and label, so parallel runs never match each
/// other's ports.
fn unique(label: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.subsec_nanos());
    format!("synth-test {label} {}-{nanos:09}", std::process::id())
}

#[cfg(unix)]
fn create(name: &str) -> Result<midir::MidiOutputConnection, String> {
    use midir::os::unix::VirtualOutput;
    let output = midir::MidiOutput::new(name).map_err(|e| e.to_string())?;
    output.create_virtual(name).map_err(|e| e.to_string())
}

#[cfg(not(unix))]
fn create(_: &str) -> Result<midir::MidiOutputConnection, String> {
    Err("no virtual ports on this platform".to_string())
}

/// A virtual port named `port_name`, once the MIDI system lists it.
fn virtual_port(port_name: &str) -> Virtual {
    let out = create(port_name).unwrap_or_else(|why| panic!("virtual MIDI port: {why}"));
    let start = Instant::now();
    loop {
        let listed = names().expect("list MIDI ports");
        if let Some(name) = listed.into_iter().find(|name| name.contains(port_name)) {
            return Virtual { name, out };
        }
        assert!(start.elapsed() < WAIT, "{port_name} never listed");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Every port `plan` picked, open, with the events they play.
fn play(plan: Plan) -> (Vec<Connection>, mpsc::Receiver<Event>) {
    let (tx, rx) = mpsc::channel();
    let connections = plan
        .ports
        .into_iter()
        .map(|port| {
            let tx = tx.clone();
            let pick = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
            open(port, pick, move |event, _| tx.send(event).unwrap()).expect("open the port")
        })
        .collect();
    (connections, rx)
}

/// The MIDI inputs of `tests/lua/midi/{name}.lua`, with `{port}` as `port`.
fn scene_midi(name: &str, port: &str) -> Vec<MidiInput> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/lua/midi")
        .join(format!("{name}.lua"));
    let source = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
        .replace("{port}", port);
    load_source(&source, name, 48000).unwrap().midi
}

/// The status of a plan playing from `port`'s device.
fn opened(port: &Virtual) -> Status {
    Status::Open(device(&port.name).expect("not a pass-through"))
}

fn next(events: &mpsc::Receiver<Event>) -> Event {
    events.recv_timeout(WAIT).expect("an event")
}

fn on(note: u8, velocity: u8) -> Event {
    Event::NoteOn {
        instrument: 0,
        note,
        velocity,
    }
}

fn off(note: u8) -> Event {
    Event::NoteOff {
        instrument: 0,
        note,
    }
}

#[test]
#[ignore = "makes a virtual MIDI port; mise run test:midi"]
fn a_named_device_plays_note_on_and_off() {
    let mut port = virtual_port(&unique("named"));
    let plan = Plan::new(names(), &scene_midi("named", &port.name));
    assert_eq!(plan.statuses(&[Ok(())]), [opened(&port)]);
    let (_connections, events) = play(plan);

    port.send(&[0x90, 60, 37]);
    port.send(&[0x80, 60, 64]);
    port.send(&[0x90, 62, 101]);
    port.send(&[0x90, 62, 0]);
    assert_eq!(next(&events), on(60, 37));
    assert_eq!(next(&events), off(60));
    assert_eq!(next(&events), on(62, 101));
    assert_eq!(next(&events), off(62));
}

#[test]
#[ignore = "makes a virtual MIDI port; mise run test:midi"]
fn a_named_device_plays_from_every_port_holding_its_name() {
    let name = unique("ports");
    let _first = virtual_port(&format!("{name} 1"));
    let mut second = virtual_port(&format!("{name} 2"));
    let plan = Plan::new(names(), &scene_midi("named", &name));
    assert_eq!(plan.ports.len(), 2, "{:?}", plan.ports);
    let opened: Vec<_> = (0..2).map(|_| Ok(())).collect();
    assert_eq!(plan.statuses(&opened).len(), 1);
    let (_connections, events) = play(plan);

    second.send(&[0x90, 60, 80]);
    assert_eq!(next(&events), on(60, 80));
}

#[test]
#[ignore = "makes a virtual MIDI port; mise run test:midi"]
fn a_channel_filtered_input_takes_only_its_channel() {
    let mut port = virtual_port(&unique("channel"));
    let (_connections, events) = play(Plan::new(names(), &scene_midi("channel", &port.name)));

    port.send(&[0x90, 60, 100]);
    port.send(&[0x91, 62, 100]);
    // one port delivers in order, so the first channel's note is not late
    assert_eq!(next(&events), on(62, 100));
    assert!(events.recv_timeout(Duration::from_millis(100)).is_err());
}

#[test]
#[ignore = "makes a virtual MIDI port; mise run test:midi"]
fn auto_skips_a_pass_through_for_the_virtual_port() {
    // stands in for Linux's `Midi Through` where the system has none
    let _through = virtual_port(&unique("Midi Through"));
    let mut port = virtual_port(&unique("auto"));
    // other controllers and test runs' ports would be picked first
    let names: Vec<String> = names()
        .unwrap()
        .into_iter()
        .filter(|name| name == &port.name || PASS_THROUGH.iter().any(|p| name.contains(p)))
        .collect();
    assert!(
        names.first().is_some_and(|name| name != &port.name),
        "no pass-through listed before {}: {names:?}",
        port.name
    );
    let plan = Plan::new(Ok(names), &scene_midi("auto", ""));
    assert_eq!(plan.statuses(&[Ok(())]), [opened(&port)]);
    let (_connections, events) = play(plan);

    port.send(&[0x90, 64, 90]);
    assert_eq!(next(&events), on(64, 90));
}

#[test]
#[ignore = "makes a virtual MIDI port; mise run test:midi"]
fn auto_plays_from_every_port() {
    let name = unique("every");
    let mut first = virtual_port(&format!("{name} 1"));
    let mut second = virtual_port(&format!("{name} 2"));
    // other controllers and test runs' ports would be opened too
    let names: Vec<String> = names()
        .unwrap()
        .into_iter()
        .filter(|listed| listed == &first.name || listed == &second.name)
        .collect();
    let plan = Plan::new(Ok(names), &scene_midi("auto", ""));
    assert_eq!(plan.statuses(&[Ok(()), Ok(())]), [Status::Ports(2)]);
    let (_connections, events) = play(plan);

    second.send(&[0x90, 64, 90]);
    assert_eq!(next(&events), on(64, 90));
    first.send(&[0x90, 60, 80]);
    assert_eq!(next(&events), on(60, 80));
}
