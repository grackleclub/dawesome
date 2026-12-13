//! A scene's MIDI input played through a virtual port the test makes.
//! Where none can be made the test passes with a CI warning, so a runner
//! without a MIDI system still runs everything else.

use std::sync::{mpsc, Once};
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
    if cfg!(target_os = "linux") && !std::path::Path::new("/dev/snd/seq").exists() {
        return Err("no /dev/snd/seq".to_string());
    }
    let output = midir::MidiOutput::new(name).map_err(|e| e.to_string())?;
    output.create_virtual(name).map_err(|e| e.to_string())
}

#[cfg(not(unix))]
fn create(_: &str) -> Result<midir::MidiOutputConnection, String> {
    Err("no virtual ports on this platform".to_string())
}

/// A virtual port named `port_name`, once the MIDI system lists it, or
/// `None` after warning that none can be made.
fn virtual_port(port_name: &str) -> Option<Virtual> {
    let out = match create(port_name) {
        Ok(out) => out,
        Err(why) => {
            static WARNED: Once = Once::new();
            WARNED.call_once(|| {
                println!("::warning title=midi::virtual MIDI unavailable: {why}");
            });
            return None;
        }
    };
    let start = Instant::now();
    loop {
        let listed = names().expect("list MIDI ports");
        if let Some(name) = listed.into_iter().find(|name| name.contains(port_name)) {
            return Some(Virtual { name, out });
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
            open(port, move |event, _| tx.send(event).unwrap()).expect("open the port")
        })
        .collect();
    (connections, rx)
}

fn scene_midi(input: &str) -> Vec<MidiInput> {
    let source = format!(
        "
        local lead = synth.instrument({{}})
        local played = synth.input.midi({input})
        played:connect(lead)
        return synth.scene({{ input = {{ played }} }})
        "
    );
    load_source(&source, "test", 48000).unwrap().midi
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
fn a_named_device_plays_note_on_and_off() {
    let Some(mut port) = virtual_port(&unique("named")) else {
        return;
    };
    let midi = scene_midi(&format!(
        "{{ device = synth.input.midi.device({{ name = {:?} }}) }}",
        port.name
    ));
    let plan = Plan::new(names(), &midi);
    assert_eq!(plan.statuses(&[Ok(())]), [Status::Open(port.name.clone())]);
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
fn a_channel_filtered_input_takes_only_its_channel() {
    let Some(mut port) = virtual_port(&unique("channel")) else {
        return;
    };
    let midi = scene_midi(&format!(
        "{{ device = synth.input.midi.device({{ name = {:?} }}), channel = 2 }}",
        port.name
    ));
    let (_connections, events) = play(Plan::new(names(), &midi));

    port.send(&[0x90, 60, 100]);
    port.send(&[0x91, 62, 100]);
    // one port delivers in order, so the first channel's note is not late
    assert_eq!(next(&events), on(62, 100));
    assert!(events.recv_timeout(Duration::from_millis(100)).is_err());
}

#[test]
fn auto_skips_a_pass_through_for_the_virtual_port() {
    // stands in for Linux's `Midi Through` where the system has none
    let Some(_through) = virtual_port(&unique("Midi Through")) else {
        return;
    };
    let Some(mut port) = virtual_port(&unique("auto")) else {
        return;
    };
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
    let plan = Plan::new(Ok(names), &scene_midi(""));
    assert_eq!(plan.statuses(&[Ok(())]), [Status::Open(port.name.clone())]);
    let (_connections, events) = play(plan);

    port.send(&[0x90, 64, 90]);
    assert_eq!(next(&events), on(64, 90));
}
