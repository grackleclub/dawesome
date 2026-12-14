//! `input.midi`: MIDI messages to note events. Each port of the devices
//! the scene's inputs name is opened once through `midir`, whose callback
//! runs on its own thread and hands each event straight to that port's
//! sink, so MIDI never waits on the keyboard or the view.

use std::fmt;
use std::time::Instant;

use crate::spec::{Device, Event, MidiInput};

/// Ports that echo what other clients send rather than a controller.
const PASS_THROUGH: [&str; 1] = ["Midi Through"];

const NOTE_OFF: u8 = 0x80;
const NOTE_ON: u8 = 0x90;

/// One input's filter and connections.
#[derive(Clone, Debug, PartialEq)]
struct Route {
    /// 1 to 16; `None` takes every channel
    channel: Option<u8>,
    instruments: Vec<usize>,
}

/// Every input on one device.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Routes(Vec<Route>);

impl Routes {
    /// Hands `play` the events `message` makes: one per instrument of each
    /// input whose channel it is on. Anything but a note on or off makes
    /// none.
    pub(crate) fn events(&self, message: &[u8], mut play: impl FnMut(Event)) {
        let &[status, note, velocity] = message else {
            return;
        };
        // a data byte with its top bit set is a status byte: malformed
        if note > 0x7F || velocity > 0x7F {
            return;
        }
        let channel = (status & 0x0F) + 1;
        let on = match (status & 0xF0, velocity) {
            (NOTE_OFF, _) | (NOTE_ON, 0) => false,
            (NOTE_ON, _) => true,
            _ => return,
        };
        let routes = self
            .0
            .iter()
            .filter(|route| route.channel.is_none_or(|wanted| wanted == channel));
        for route in routes {
            for &instrument in &route.instruments {
                play(if on {
                    Event::NoteOn {
                        instrument,
                        note,
                        velocity,
                    }
                } else {
                    Event::NoteOff { instrument, note }
                });
            }
        }
    }
}

/// Which of `names` `device` opens, by index: every port of the device,
/// since some send notes on a port other than their first. ALSA's names
/// carry client and port numbers, so a named device matches a port name
/// holding it.
pub(crate) fn pick<S: AsRef<str>>(names: &[S], device: &Device) -> Vec<usize> {
    let first = names.iter().find_map(|name| self::device(name.as_ref()));
    let wanted = |name: &str| match device {
        Device::Auto => first.is_some() && self::device(name) == first,
        Device::Named(part) => name.contains(part.as_str()),
    };
    (0..names.len())
        .filter(|&at| wanted(names[at].as_ref()))
        .collect()
}

/// What became of one device the scene names, for the view.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Status {
    /// playing from the device of this name
    Open(String),
    /// no port matched the device of this label
    NotFound(String),
    /// the MIDI system could not be read or the port opened
    Failed(String),
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open(name) => write!(f, "midi {name}"),
            Self::NotFound(device) => write!(f, "midi: {device} not found"),
            Self::Failed(why) => write!(f, "midi: {why}"),
        }
    }
}

impl Status {
    /// Record this status: an open port is the narrative, a device left
    /// unplayed is probably not what the scene meant.
    pub(crate) fn log(&self) {
        match self {
            Self::Open(name) => tracing::info!(device = %name, "midi"),
            Self::NotFound(device) => tracing::warn!(%device, "midi device not found"),
            Self::Failed(why) => tracing::warn!("midi: {why}"),
        }
    }
}

/// One port to open, with every input whose device picked it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Port {
    pub(crate) name: String,
    pub(crate) routes: Routes,
}

impl Port {
    /// The input this port is, as note events name it.
    pub(crate) fn from(&self) -> String {
        format!(
            "midi {}",
            device(&self.name).unwrap_or_else(|| self.name.clone())
        )
    }
}

/// The ports a scene's inputs open, one per port however many inputs
/// pick it, and each device's ports.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Plan {
    pub(crate) ports: Vec<Port>,
    /// each distinct device, with its indexes in `ports`, or why it has none
    devices: Vec<(Device, Result<Vec<usize>, Status>)>,
}

impl Plan {
    /// Inputs matched against the port `names` the MIDI system listed, or
    /// the reason it could not list them.
    pub(crate) fn new(names: Result<Vec<String>, String>, inputs: &[MidiInput]) -> Self {
        let mut plan = Self {
            ports: Vec::new(),
            devices: Vec::new(),
        };
        for input in inputs {
            let ports = match plan
                .devices
                .iter()
                .find(|(device, _)| *device == input.device)
            {
                Some((_, ports)) => ports.clone(),
                None => {
                    let ports = plan.ports(&names, &input.device);
                    plan.devices.push((input.device.clone(), ports.clone()));
                    ports
                }
            };
            for port in ports.unwrap_or_default() {
                plan.ports[port].routes.0.push(Route {
                    channel: input.channel,
                    instruments: input.instruments.clone(),
                });
            }
        }
        plan
    }

    fn ports(
        &mut self,
        names: &Result<Vec<String>, String>,
        device: &Device,
    ) -> Result<Vec<usize>, Status> {
        let names = names.as_ref().map_err(|why| Status::Failed(why.clone()))?;
        let picked = pick(names, device);
        if picked.is_empty() {
            return Err(Status::NotFound(device.label().to_string()));
        }
        Ok(picked.into_iter().map(|at| self.port(&names[at])).collect())
    }

    /// The index of the port `name` in `ports`, added if new.
    fn port(&mut self, name: &str) -> usize {
        if let Some(port) = self.ports.iter().position(|port| port.name == name) {
            return port;
        }
        self.ports.push(Port {
            name: name.to_string(),
            routes: Routes::default(),
        });
        self.ports.len() - 1
    }

    /// One status per distinct device, given what opening each of `ports`
    /// came to. A device plays if any of its ports opened. `auto` finding
    /// no controller says nothing.
    pub(crate) fn statuses(&self, opened: &[Result<(), String>]) -> Vec<Status> {
        let mut statuses: Vec<Status> = Vec::new();
        for (device, ports) in &self.devices {
            let status = match ports {
                Ok(ports) => match ports.iter().find(|&&port| opened[port].is_ok()) {
                    Some(&port) => {
                        let name = &self.ports[port].name;
                        Status::Open(self::device(name).unwrap_or_else(|| name.clone()))
                    }
                    None => Status::Failed(opened[ports[0]].clone().err().unwrap_or_default()),
                },
                Err(Status::NotFound(_)) if *device == Device::Auto => continue,
                Err(status) => status.clone(),
            };
            // two devices on one port show it once
            if !statuses.contains(&status) {
                statuses.push(status);
            }
        }
        statuses
    }
}

/// Every port the MIDI system lists, by name.
pub(crate) fn names() -> Result<Vec<String>, String> {
    let input = midir::MidiInput::new("synth").map_err(|e| e.to_string())?;
    Ok(input
        .ports()
        .iter()
        .map(|port| input.port_name(port).unwrap_or_default())
        .collect())
}

/// The name each connected device reports, once each, in port order:
/// system pass-throughs are left out.
pub fn devices() -> Result<Vec<String>, String> {
    let mut devices: Vec<String> = Vec::new();
    for name in names()?.iter().filter_map(|port| device(port)) {
        if !devices.contains(&name) {
            devices.push(name);
        }
    }
    Ok(devices)
}

/// The device a port of `name` belongs to, or `None` for a pass-through.
/// ALSA names a port `client:port client_id:port_id`; the ids change on
/// every reconnect, so only the client is kept.
fn device(name: &str) -> Option<String> {
    if PASS_THROUGH.iter().any(|system| name.contains(system)) {
        return None;
    }
    let alsa = name.rsplit_once(' ').and_then(|(rest, ids)| {
        let (client, port) = ids.split_once(':')?;
        let numeric = |id: &str| !id.is_empty() && id.chars().all(|c| c.is_ascii_digit());
        (numeric(client) && numeric(port)).then_some(rest)
    });
    let name = match alsa {
        Some(rest) => rest.split_once(':').map_or(rest, |(client, _)| client),
        None => name,
    };
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// An open port; closed on drop.
pub(crate) struct Connection {
    _port: midir::MidiInputConnection<()>,
}

/// Open `port`, handing `sink` each event its routes make and when its
/// message arrived.
pub(crate) fn open<F>(port: Port, mut sink: F) -> Result<Connection, String>
where
    F: FnMut(Event, Instant) + Send + 'static,
{
    // a connection takes its MidiInput, so each port gets its own
    let mut input = midir::MidiInput::new("synth").map_err(|e| e.to_string())?;
    // some gear sends it every 300 ms; it plays nothing
    input.ignore(midir::Ignore::ActiveSense);
    let found = input
        .ports()
        .into_iter()
        .find(|found| input.port_name(found).is_ok_and(|name| name == port.name))
        .ok_or_else(|| format!("{} is gone", port.name))?;
    let routes = port.routes;
    let callback = move |_: u64, message: &[u8], _: &mut ()| {
        let read = Instant::now();
        routes.events(message, |event| sink(event, read));
    };
    input
        .connect(&found, "synth input", callback, ())
        .map(|port| Connection { _port: port })
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod end_to_end;
#[cfg(test)]
mod tests;
