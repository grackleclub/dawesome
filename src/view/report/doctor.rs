use super::*;

/// The terminal dawesome runs in, and how it gates keyboard notes.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Environment {
    pub terminal: String,
    pub tmux: bool,
    pub key_release: bool,
    pub gating: GatingName,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GatingName {
    Held,
    Fixed,
}

impl Environment {
    pub fn now(gating: Gating) -> Self {
        Self {
            terminal: std::env::var(crate::env::TERM).unwrap_or_default(),
            tmux: std::env::var(crate::env::TMUX).is_ok(),
            key_release: matches!(gating, Gating::Held),
            gating: match gating {
                Gating::Held => GatingName::Held,
                Gating::Fixed => GatingName::Fixed,
            },
        }
    }

    /// What in this environment needs fixing, one line each.
    pub fn warnings(&self) -> Vec<&'static str> {
        let mut warnings = Vec::new();
        if self.tmux {
            warnings.push("tmux blocks the kitty keyboard protocol; re-run outside tmux");
        }
        // the cost of no key release, said where it can be fixed rather than
        // left to sound like a fault in the engine
        if !self.key_release {
            warnings.push(
                "no key release: every note lasts the keyboard's gate, and a held key \
                 sounds once, then again at the OS repeat delay; a terminal with the \
                 kitty keyboard protocol reports release",
            );
        }
        warnings
    }
}

impl Pretty for Environment {
    fn pretty(&self, color: bool) -> String {
        let (release, mode) = match self.gating {
            GatingName::Held => ("yes", "held notes"),
            // the length is the keyboard's gate, which belongs to a scene
            GatingName::Fixed => ("no", "fixed length (keyboard gate)"),
        };
        table::pairs(
            "environment",
            &[
                ("terminal", self.terminal.clone()),
                (
                    "multiplexer",
                    if self.tmux { "tmux" } else { "none" }.to_string(),
                ),
                ("key release", release.to_string()),
                ("gating", mode.to_string()),
            ],
            false,
            color,
        )
    }
}

/// `dawesome doctor`: environment, MIDI ports, settings, and missing stock
/// files
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Doctor {
    pub environment: Environment,
    pub realtime: Realtime,
    pub midi: Midi,
    pub config: ConfigReport,
    pub missing: Vec<MissingStock>,
}

/// Whether the audio callback threads, output.audio's and input.audio's,
/// would run at realtime priority, as `linux.realtime.priority` asks, found
/// without opening a stream.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Realtime {
    pub status: RealtimeStatus,
    /// the priority it would get, where it would get one
    pub priority: Option<u32>,
    /// why `SCHED_FIFO` would be refused, where neither way works
    pub direct: Option<String>,
    /// why rtkit would be refused, where neither way works
    pub rtkit: Option<String>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RealtimeStatus {
    /// priority 0 turns it off
    Off,
    SchedFifo,
    Rtkit,
    /// macOS promotes the callback itself, and Windows through cpal
    NotNeeded,
    Unavailable,
}

impl Realtime {
    pub fn now(priority: u32) -> Self {
        Self::from_readiness(crate::audio::realtime::readiness(priority))
    }

    pub(crate) fn from_readiness(readiness: Readiness) -> Self {
        let (status, priority, direct, rtkit) = match readiness {
            Readiness::Off => (RealtimeStatus::Off, None, None, None),
            Readiness::Direct => (RealtimeStatus::SchedFifo, None, None, None),
            Readiness::Rtkit { priority } => (RealtimeStatus::Rtkit, Some(priority), None, None),
            Readiness::NotNeeded => (RealtimeStatus::NotNeeded, None, None, None),
            Readiness::Unavailable { direct, rtkit } => {
                (RealtimeStatus::Unavailable, None, Some(direct), Some(rtkit))
            }
        };
        Self {
            status,
            priority,
            direct,
            rtkit,
        }
    }

    /// What needs fixing, one line each.
    pub fn warnings(&self) -> Vec<&'static str> {
        match self.status {
            RealtimeStatus::Unavailable => vec![
                "the audio callbacks, output and input, will run at normal priority, \
                 where other programs can delay them into a gap; start rtkit-daemon, or \
                 give this user an rtprio limit (the audio group, or limits.conf)",
            ],
            _ => Vec::new(),
        }
    }
}

impl Pretty for Realtime {
    fn pretty(&self, color: bool) -> String {
        let status = match self.status {
            RealtimeStatus::Off => "off (linux.realtime.priority is 0)".to_string(),
            RealtimeStatus::SchedFifo => "SCHED_FIFO, within this user's rtprio limit".to_string(),
            RealtimeStatus::Rtkit => match self.priority {
                Some(priority) => format!("rtkit, at priority {priority}"),
                None => "rtkit".to_string(),
            },
            RealtimeStatus::NotNeeded => "not needed on this platform".to_string(),
            RealtimeStatus::Unavailable => "unavailable".to_string(),
        };
        let mut rows = vec![("status", status)];
        if let Some(direct) = &self.direct {
            rows.push(("SCHED_FIFO", direct.clone()));
        }
        if let Some(rtkit) = &self.rtkit {
            rows.push(("rtkit", rtkit.clone()));
        }
        table::pairs("realtime", &rows, false, color)
    }
}

/// A stock file the home folder lacks: deleted, or new since it was made.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct MissingStock {
    pub path: String,
    /// the command that writes it back
    pub restore: String,
}

impl MissingStock {
    pub fn new(path: &str) -> Self {
        Self {
            path: path.to_string(),
            restore: crate::script::SYNC.to_string(),
        }
    }
}

impl Pretty for Doctor {
    fn pretty(&self, color: bool) -> String {
        let mut out = self.environment.pretty(color);
        out.push('\n');
        out += &self.realtime.pretty(color);
        out.push('\n');
        out += &self.midi.pretty(color);
        out.push('\n');
        out += &self.config.pretty(color);
        if !self.missing.is_empty() {
            let rows: Vec<(&str, String)> = self
                .missing
                .iter()
                .map(|missing| (missing.path.as_str(), missing.restore.clone()))
                .collect();
            out.push('\n');
            out += &table::pairs("missing stock files", &rows, false, color);
        }
        out
    }
}

/// Every MIDI port the system lists, or why it could not list them.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Midi {
    pub error: Option<String>,
    pub ports: Vec<MidiPort>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct MidiPort {
    pub name: String,
    pub pass_through: bool,
    /// opened by `daw.input.midi.device.auto`
    pub auto: bool,
}

impl Midi {
    pub fn now() -> Self {
        Self::new(crate::input::midi::names())
    }

    pub(crate) fn new(names: Result<Vec<String>, String>) -> Self {
        let names = match names {
            Ok(names) => names,
            Err(why) => {
                return Self {
                    error: Some(why),
                    ports: Vec::new(),
                };
            }
        };
        let auto = crate::input::midi::pick(&names, &Device::Auto);
        let ports = names
            .into_iter()
            .enumerate()
            .map(|(at, name)| MidiPort {
                pass_through: crate::input::midi::pass_through(&name),
                auto: auto.contains(&at),
                name,
            })
            .collect();
        Self { error: None, ports }
    }
}

impl Pretty for Midi {
    fn pretty(&self, color: bool) -> String {
        let rows: Vec<(&str, String)> = match &self.error {
            Some(why) => vec![("error", why.clone())],
            None if self.ports.is_empty() => vec![("ports", "none".to_string())],
            None => self
                .ports
                .iter()
                .map(|port| {
                    let what = match (port.auto, port.pass_through) {
                        (true, _) => "auto",
                        (false, true) => "pass-through",
                        (false, false) => "",
                    };
                    (port.name.as_str(), what.to_string())
                })
                .collect(),
        };
        table::pairs("midi", &rows, false, color)
    }
}
