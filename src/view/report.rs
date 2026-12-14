//! Each command's result as data, and as people read it.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;

use crate::input::keyboard::Gating;
use crate::spec::{Config, Device, Diagnostic, Scene, Severity};

use super::format::Pretty;
use super::table;

/// `synth version`: the release, which also versions every other
/// command's fields.
#[derive(Serialize)]
pub struct Version {
    pub version: &'static str,
}

impl Pretty for Version {
    fn pretty(&self, _color: bool) -> String {
        format!("synth {}\n", self.version)
    }
}

/// The terminal synth runs in, and how it gates keyboard notes.
#[derive(Serialize)]
pub struct Environment {
    pub terminal: String,
    pub tmux: bool,
    pub key_release: bool,
    pub gating: GatingName,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GatingName {
    Held,
    Fixed,
}

impl Environment {
    pub fn now(gating: Gating) -> Self {
        Self {
            terminal: std::env::var("TERM").unwrap_or_default(),
            tmux: std::env::var("TMUX").is_ok(),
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

/// `synth doctor`: environment, MIDI ports, config, and built-in copies
/// for custom
#[derive(Serialize)]
pub struct Doctor {
    pub environment: Environment,
    pub midi: Midi,
    pub config: ConfigReport,
    pub builtins: Vec<Builtin>,
}

impl Pretty for Doctor {
    fn pretty(&self, color: bool) -> String {
        let mut out = self.environment.pretty(color);
        out.push('\n');
        out += &self.midi.pretty(color);
        out.push('\n');
        out += &self.config.pretty(color);
        if !self.builtins.is_empty() {
            out.push('\n');
            out += &builtins(&self.builtins, color);
        }
        out
    }
}

/// Every MIDI port the system lists, or why it could not list them.
#[derive(Serialize)]
pub struct Midi {
    pub error: Option<String>,
    pub ports: Vec<MidiPort>,
}

#[derive(Serialize)]
pub struct MidiPort {
    pub name: String,
    pub pass_through: bool,
    /// opened by `synth.input.midi.device.auto`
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

/// The line naming an out-of-date `config.lua` and what brings it up to date.
pub const OUTDATED: &str = "config.lua is old; `synth config` adds newer options";

/// Where `config.lua` is looked for, and the settings in effect, by the
/// names `config.lua` gives them; times are in ms.
#[derive(Serialize)]
pub struct ConfigReport {
    /// `None` when there is no folder to look in
    pub file: Option<PathBuf>,
    pub file_exists: bool,
    /// 0 leaves it to the platform, as in `config.lua`
    pub buffer_frames: u32,
    pub queue: usize,
    pub custom_dir: Option<PathBuf>,
    pub input: InputReport,
    pub tui: TuiReport,
    pub log: LogReport,
}

#[derive(Serialize)]
pub struct InputReport {
    pub audio: InputAudioReport,
}

#[derive(Serialize)]
pub struct InputAudioReport {
    /// 0 is the loudest
    pub channel: usize,
}

#[derive(Serialize)]
pub struct TuiReport {
    pub poll: f64,
    pub meter_hold: f64,
    pub meter_fall: f64,
    pub meter_floor: f32,
    pub meter_latency: LatencyReport,
    pub meter_fps: Limits,
    pub faults: usize,
}

#[derive(Serialize)]
pub struct LatencyReport {
    pub window: f64,
    pub records: usize,
    pub floor: f32,
    pub ceil: f32,
    pub input: Limits,
    pub midi: Limits,
    pub render: Limits,
    pub output: Limits,
    pub total: Limits,
}

/// Where a reading turns yellow, then red.
#[derive(Serialize)]
pub struct Limits {
    pub warn: f32,
    pub danger: f32,
}

#[derive(Serialize)]
pub struct LogReport {
    /// the least severe event recorded
    pub level: Severity,
    /// hours of rotated files kept
    pub age_hours: u64,
    /// KiB of log kept
    pub size_kb: u64,
    /// true: a rotated file goes once past either bound; false: both
    pub strict: bool,
}

fn ms(duration: Duration) -> f64 {
    duration.as_nanos() as f64 / 1e6
}

impl ConfigReport {
    pub fn new(path: Option<&Path>, config: &Config) -> Self {
        let limits = |budget: crate::spec::Budget| Limits {
            warn: budget.warn,
            danger: budget.danger,
        };
        let tui = &config.tui;
        Self {
            file: path.map(Path::to_path_buf),
            file_exists: path.is_some_and(Path::exists),
            buffer_frames: config.buffer_frames.unwrap_or(0),
            queue: config.queue,
            custom_dir: config.custom_dir.clone(),
            input: InputReport {
                audio: InputAudioReport {
                    channel: config.input.audio.channel,
                },
            },
            tui: TuiReport {
                poll: ms(tui.poll),
                meter_hold: ms(tui.meter_hold),
                meter_fall: ms(tui.meter_fall),
                meter_floor: tui.meter_floor_db,
                meter_latency: LatencyReport {
                    window: ms(tui.latency_window),
                    records: tui.latency_records,
                    floor: tui.latency_floor_ms,
                    ceil: tui.latency_ceil_ms,
                    input: limits(tui.input_budget),
                    midi: limits(tui.midi_budget),
                    render: limits(tui.render_budget),
                    output: limits(tui.output_budget),
                    total: limits(tui.total_budget),
                },
                meter_fps: limits(tui.fps),
                faults: tui.faults,
            },
            log: LogReport {
                level: config.log.level,
                age_hours: config.log.age_hours,
                size_kb: config.log.size_kb,
                strict: config.log.strict,
            },
        }
    }
}

impl Pretty for ConfigReport {
    fn pretty(&self, color: bool) -> String {
        let file = match &self.file {
            Some(path) if self.file_exists => path.display().to_string(),
            Some(path) => format!("{} (none; defaults)", path.display()),
            None => "no XDG_CONFIG_HOME or HOME (defaults)".to_string(),
        };
        let buffer = match self.buffer_frames {
            0 => "platform default".to_string(),
            frames => format!("{frames} frames"),
        };
        let ms = |ms: f64| format!("{ms} ms");
        let budget = |b: &Limits| format!("warn {} ms, red {} ms", b.warn, b.danger);
        let tui = &self.tui;
        let latency = &tui.meter_latency;
        table::pairs(
            "config",
            &[
                ("file", file),
                ("buffer", buffer),
                ("queue", format!("{} events", self.queue)),
                (
                    "custom_dir",
                    match &self.custom_dir {
                        Some(dir) => dir.display().to_string(),
                        None => "none (no HOME)".to_string(),
                    },
                ),
                (
                    "input.audio meter",
                    match self.input.audio.channel {
                        0 => "loudest channel".to_string(),
                        n => format!("channel {n}"),
                    },
                ),
                ("tui poll", ms(tui.poll)),
                ("meter hold", ms(tui.meter_hold)),
                ("meter fall", ms(tui.meter_fall)),
                ("meter floor", format!("{} dB", tui.meter_floor)),
                ("latency window", ms(latency.window)),
                ("latency records", latency.records.to_string()),
                (
                    "latency scale",
                    format!("{} to {} ms", latency.floor, latency.ceil),
                ),
                ("latency input", budget(&latency.input)),
                ("latency midi", budget(&latency.midi)),
                ("latency render", budget(&latency.render)),
                ("latency output", budget(&latency.output)),
                ("latency total", budget(&latency.total)),
                (
                    "fps",
                    format!(
                        "warn below {}, red below {}",
                        tui.meter_fps.warn, tui.meter_fps.danger
                    ),
                ),
                ("faults", tui.faults.to_string()),
                ("log level", self.log.level.label().to_string()),
                (
                    "log pruned",
                    format!(
                        "past {} h {} {} KiB",
                        self.log.age_hours,
                        if self.log.strict { "or" } else { "and" },
                        self.log.size_kb,
                    ),
                ),
            ],
            false,
            color,
        )
    }
}

/// `synth config`: what it changed beside the file, and the settings the
/// saved file gives.
#[derive(Serialize)]
pub struct ConfigEdit {
    /// newer options were added to an out-of-date file
    pub rebuilt: bool,
    pub luarc: Option<Luarc>,
    pub config: ConfigReport,
}

impl Pretty for ConfigEdit {
    fn pretty(&self, color: bool) -> String {
        let mut out = String::new();
        if let (true, Some(file)) = (self.rebuilt, &self.config.file) {
            let _ = writeln!(out, "added newer options to {}", file.display());
        }
        if let Some(luarc) = &self.luarc {
            out += &luarc.pretty(color);
        }
        out + &self.config.pretty(color)
    }
}

/// What `config` or `custom` did to the `.luarc.json` at `path` so the
/// language server loads synth's definitions.
#[derive(Serialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Luarc {
    /// it already does
    Loads { path: PathBuf },
    /// there was none
    Wrote { path: PathBuf },
    /// `folder` was added to the user's file
    Added { path: PathBuf, folder: PathBuf },
    /// left to the user, who adds `line`
    ByHand { path: PathBuf, line: String },
}

impl Pretty for Luarc {
    fn pretty(&self, _color: bool) -> String {
        match self {
            Self::Loads { .. } => String::new(),
            Self::Wrote { path } => format!("wrote {}\n", path.display()),
            Self::Added { path, folder } => {
                format!("added {} to {}\n", folder.display(), path.display())
            }
            Self::ByHand { path, line } => format!(
                "to load synth's definitions, add to {}:\n  {line}\n",
                path.display()
            ),
        }
    }
}

/// One built-in module and whether its copy is edited.
#[derive(Serialize)]
pub struct Builtin {
    pub name: &'static str,
    pub state: BuiltinState,
    /// the copy, when it is edited
    pub path: Option<PathBuf>,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BuiltinState {
    BuiltIn,
    Edited,
    /// edited, and the built-in has changed since
    EditedBehind,
}

impl Builtin {
    pub fn list(states: &[(&'static str, crate::script::builtins::State)]) -> Vec<Self> {
        use crate::script::builtins::State;
        states
            .iter()
            .map(|(name, state)| {
                let (state, path) = match state {
                    State::BuiltIn => (BuiltinState::BuiltIn, None),
                    State::Edited(path) => (BuiltinState::Edited, Some(path.clone())),
                    State::EditedBehind(path) => (BuiltinState::EditedBehind, Some(path.clone())),
                };
                Builtin { name, state, path }
            })
            .collect()
    }
}

fn builtins(list: &[Builtin], color: bool) -> String {
    let rows: Vec<(&str, String)> = list
        .iter()
        .map(|builtin| {
            let path = || builtin.path.as_deref().unwrap_or(Path::new("")).display();
            let value = match builtin.state {
                BuiltinState::BuiltIn => "built in".to_string(),
                BuiltinState::Edited => format!("edited: {}", path()),
                BuiltinState::EditedBehind => format!("edited, built-in newer: {}", path()),
            };
            (builtin.name, value)
        })
        .collect();
    table::pairs("built-in copies", &rows, false, color)
}

/// `synth custom`: what it changed in the custom folder at `path`.
#[derive(Serialize)]
pub struct Custom {
    pub path: PathBuf,
    /// each file written or left behind, by its path in the folder
    pub files: Vec<FileChange>,
    pub luarc: Option<Luarc>,
    /// `path` as the user would type it
    #[serde(skip)]
    pub location: String,
}

/// One file in the custom folder and what `synth custom` did to it.
#[derive(Serialize)]
pub struct FileChange {
    /// relative to the custom folder, `/`-separated
    pub path: String,
    pub action: FileAction,
    /// the built-in it copies, if any
    #[serde(skip)]
    pub builtin: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FileAction {
    /// a new file
    Added,
    /// a file replaced by a newer built-in
    Updated,
    /// an edited copy, left alone
    Kept,
    /// an edited copy, left alone though its built-in has changed since
    Behind,
}

impl FileAction {
    fn verb(self) -> &'static str {
        match self {
            Self::Added => "added",
            Self::Updated => "updated",
            Self::Kept => "kept",
            Self::Behind => "behind",
        }
    }
}

impl FileChange {
    pub fn added(path: String) -> Self {
        Self {
            path,
            action: FileAction::Added,
            builtin: None,
        }
    }

    /// The copies `synth custom` wrote or kept; one already current is
    /// left out.
    pub fn builtins(wrote: &[(&'static str, crate::script::builtins::Wrote)]) -> Vec<Self> {
        use crate::script::builtins::{relative, Wrote};
        wrote
            .iter()
            .filter_map(|(name, wrote)| {
                let action = match wrote {
                    Wrote::Written => FileAction::Added,
                    Wrote::Refreshed => FileAction::Updated,
                    Wrote::Kept => FileAction::Kept,
                    Wrote::KeptBehind => FileAction::Behind,
                    Wrote::Current => return None,
                };
                Some(Self {
                    path: relative(name),
                    action,
                    builtin: Some(name),
                })
            })
            .collect()
    }
}

/// One file's line under the custom folder's header, verbs aligned.
fn file_line(verb: &str, path: &str) -> String {
    format!("  {verb:<7}  {path}\n")
}

impl Luarc {
    /// The custom folder's `.luarc.json` as one of its file lines, or the
    /// line to add by hand.
    pub fn file_line(&self) -> String {
        match self {
            Self::Loads { .. } => String::new(),
            Self::Wrote { .. } => file_line(FileAction::Added.verb(), ".luarc.json"),
            Self::Added { .. } => file_line(FileAction::Updated.verb(), ".luarc.json"),
            by_hand @ Self::ByHand { .. } => by_hand.pretty(false),
        }
    }
}

impl Pretty for Custom {
    fn pretty(&self, _color: bool) -> String {
        let mut out = format!("{}\n", self.location);
        for file in &self.files {
            out += &file_line(file.action.verb(), &file.path);
        }
        if let Some(luarc) = &self.luarc {
            out += &luarc.file_line();
        }
        out
    }
}

/// `synth custom --path`: the custom folder.
#[derive(Serialize)]
pub struct CustomPath {
    pub path: PathBuf,
}

impl Pretty for CustomPath {
    fn pretty(&self, _color: bool) -> String {
        format!("{}\n", self.path.display())
    }
}

/// `synth check`: everything known about a baked scene. Computes nothing:
/// every figure is already a field on [`Scene`] or its reports.
#[derive(Serialize)]
pub struct Check {
    pub path: PathBuf,
    /// Hz the scene was baked at
    pub rate: u32,
    pub bpm: f32,
    pub events: usize,
    pub seconds: f64,
    pub sequences: Vec<SequenceReport>,
    pub instruments: Vec<InstrumentReport>,
    pub filter: Option<FilterReport>,
    /// about the scene as a whole: tuning, then build, then what it logged
    pub diagnostics: Vec<DiagnosticReport>,
    pub structure: Vec<NodeReport>,
    /// nothing at `warn` or above
    pub ok: bool,
    /// the least severe diagnostic the human format shows
    #[serde(skip)]
    pub least: Severity,
}

#[derive(Serialize)]
pub struct SequenceReport {
    pub division: f32,
    pub step_ms: f32,
    pub chain: usize,
    pub loops: usize,
    pub steps: usize,
}

#[derive(Serialize)]
pub struct InstrumentReport {
    pub name: String,
    pub frames: usize,
    pub peak: f32,
    pub dc: f32,
    pub seam: f32,
    pub clamped: usize,
    pub envelope: EnvelopeReport,
    pub diagnostics: Vec<DiagnosticReport>,
}

#[derive(Serialize)]
pub struct EnvelopeReport {
    pub attack_samples: usize,
    pub decay_samples: usize,
    pub sustain_level: f32,
    pub release_samples: usize,
}

#[derive(Serialize)]
pub struct FilterReport {
    pub kind: &'static str,
    pub cutoff: f64,
    pub resonance: Option<f64>,
    pub gain: Option<f64>,
    pub diagnostics: Vec<DiagnosticReport>,
}

#[derive(Serialize)]
pub struct DiagnosticReport {
    pub severity: Severity,
    pub kind: &'static str,
    pub message: String,
    /// `file:line` of the constructor that built the value it is about
    pub at: Option<String>,
    /// what the scene attached, in its order: `synth.log` fields
    pub fields: serde_json::Map<String, serde_json::Value>,
}

impl From<&Diagnostic> for DiagnosticReport {
    fn from(diagnostic: &Diagnostic) -> Self {
        Self {
            severity: diagnostic.severity(),
            kind: diagnostic.kind.label(),
            message: diagnostic.message.clone(),
            at: diagnostic.at.clone(),
            fields: diagnostic.fields.iter().cloned().collect(),
        }
    }
}

impl std::fmt::Display for DiagnosticReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)?;
        for (key, value) in &self.fields {
            write!(f, " {key}={value}")?;
        }
        match &self.at {
            Some(at) => write!(f, "  ({at}, {})", self.kind),
            None => write!(f, "  ({})", self.kind),
        }
    }
}

/// One table a constructor built: where it sits, which constructor, and
/// the `file:line` that called it.
#[derive(Serialize)]
pub struct NodeReport {
    pub path: String,
    pub kind: String,
    pub at: String,
}

fn diagnostics(list: &[Diagnostic]) -> Vec<DiagnosticReport> {
    list.iter().map(DiagnosticReport::from).collect()
}

impl Check {
    pub fn new(path: &Path, scene: &Scene, rate: u32, least: Severity) -> Self {
        Self {
            path: path.to_path_buf(),
            rate,
            bpm: scene.bpm,
            events: scene.timeline.events.len(),
            seconds: scene.timeline.total_samples as f64 / rate as f64,
            sequences: scene
                .sequences
                .iter()
                .map(|sequence| SequenceReport {
                    division: sequence.division,
                    step_ms: sequence.step_ms,
                    chain: sequence.chain,
                    loops: sequence.loops,
                    steps: sequence.steps,
                })
                .collect(),
            instruments: scene
                .reports
                .iter()
                .map(|(name, report)| InstrumentReport {
                    name: name.clone(),
                    frames: report.frames,
                    peak: report.peak,
                    dc: report.dc,
                    seam: report.seam,
                    clamped: report.clamped,
                    envelope: EnvelopeReport {
                        attack_samples: report.attack,
                        decay_samples: report.decay,
                        sustain_level: report.sustain_level,
                        release_samples: report.release,
                    },
                    diagnostics: diagnostics(&report.diagnostics),
                })
                .collect(),
            filter: scene.filter_report.as_ref().map(|report| FilterReport {
                kind: report.kind,
                cutoff: report.cutoff,
                resonance: report.resonance,
                gain: report.gain,
                diagnostics: diagnostics(&report.diagnostics),
            }),
            diagnostics: scene
                .tuning_diagnostics
                .iter()
                .chain(&scene.diagnostics)
                .chain(&scene.logged)
                .map(DiagnosticReport::from)
                .collect(),
            structure: scene
                .structure
                .iter()
                .map(|node| NodeReport {
                    path: node.path.clone(),
                    kind: node.kind.clone(),
                    at: node.at.clone(),
                })
                .collect(),
            ok: scene.clean(),
            least,
        }
    }
}

impl Pretty for Check {
    fn pretty(&self, color: bool) -> String {
        let rate = self.rate;
        let ms = |samples: usize| format!("{:.1} ms", samples as f64 * 1000.0 / rate as f64);
        let mut out = String::new();

        if !self.sequences.is_empty() {
            out += &table::pairs(
                &format!("scene  ({})", self.path.display()),
                &[
                    ("bpm", format!("{:.0}", self.bpm)),
                    ("events", table::commas(self.events)),
                    ("length", format!("{:.1} s", self.seconds)),
                ],
                true,
                color,
            );
            out.push('\n');
        }

        for (i, sequence) in self.sequences.iter().enumerate() {
            let mut rows = vec![
                ("division", format!("{:.0}", sequence.division)),
                ("step", format!("{:.1} ms", sequence.step_ms)),
            ];
            if sequence.chain > 0 {
                rows.push((
                    "chain",
                    format!("{} × {}", table::commas(sequence.chain), sequence.loops),
                ));
            }
            rows.push(("steps", table::commas(sequence.steps)));
            out += &table::pairs(&format!("sequence play[{}]", i + 1), &rows, true, color);
            out.push('\n');
        }

        for report in &self.instruments {
            let name = &report.name;
            out += &table::pairs(
                &format!("instrument {name}  (rate {rate})"),
                &[
                    ("frames", table::commas(report.frames)),
                    ("peak", format!("{:.3}", report.peak)),
                    ("dc", format!("{:+.4}", report.dc)),
                    ("seam", format!("{:.4}", report.seam)),
                    ("clamped", table::commas(report.clamped)),
                ],
                true,
                color,
            );
            out.push('\n');

            let envelope = &report.envelope;
            out += &table::columns(
                "envelope",
                &["segment", "samples", "duration"],
                vec![
                    vec![
                        "attack".into(),
                        table::commas(envelope.attack_samples),
                        ms(envelope.attack_samples),
                    ],
                    vec![
                        "decay".into(),
                        table::commas(envelope.decay_samples),
                        ms(envelope.decay_samples),
                    ],
                    vec![
                        "sustain".into(),
                        "—".into(),
                        format!("{:.3}", envelope.sustain_level),
                    ],
                    vec![
                        "release".into(),
                        table::commas(envelope.release_samples),
                        ms(envelope.release_samples),
                    ],
                ],
                color,
            );

            for diagnostic in quiet(&report.diagnostics, self.least) {
                let _ = writeln!(
                    out,
                    "  {}  {name}: {diagnostic}",
                    diagnostic.severity.label()
                );
            }
            out.push('\n');
        }

        if let Some(report) = &self.filter {
            let mut rows = vec![
                ("kind", report.kind.to_string()),
                ("cutoff", format!("{} Hz", report.cutoff)),
            ];
            if let Some(resonance) = report.resonance {
                rows.push(("resonance", format!("{resonance:.2}")));
            }
            if let Some(gain) = report.gain {
                rows.push(("gain", format!("{gain:+.1} dB")));
            }
            out += &table::pairs("filter  (summed output)", &rows, true, color);
            for diagnostic in quiet(&report.diagnostics, self.least) {
                let _ = writeln!(
                    out,
                    "  {}  filter: {diagnostic}",
                    diagnostic.severity.label()
                );
            }
            out.push('\n');
        }

        let scene_wide: Vec<_> = quiet(&self.diagnostics, self.least).collect();
        for diagnostic in &scene_wide {
            let _ = writeln!(out, "  {}  {diagnostic}", diagnostic.severity.label());
        }
        if !scene_wide.is_empty() {
            out.push('\n');
        }

        // where every value came from: the path is what a reload will match on,
        // and the line is where to look when a value is wrong
        let rows = self
            .structure
            .iter()
            .map(|node| {
                let path = if node.path.is_empty() {
                    "(root)".to_string()
                } else {
                    node.path.clone()
                };
                vec![path, node.kind.clone(), node.at.clone()]
            })
            .collect();
        out += &table::columns("structure", &["path", "kind", "made at"], rows, color);
        out.push('\n');

        if self.ok {
            out += "  ok\n";
        }
        out
    }
}

impl Pretty for crate::install::InstallReport {
    fn pretty(&self, _color: bool) -> String {
        let bin = crate::install::BIN;
        let location = &self.location;
        let mut out = format!("{bin} installed to {location}\n");
        if let Some(profile) = &self.added_to {
            let _ = writeln!(
                out,
                "added {location} to $PATH in {profile}; open a new terminal to use it"
            );
        }
        if let Some(fix) = &self.fix {
            let _ = writeln!(out, "{location} not in $PATH. To fix, run:\n  {fix}");
        }
        let _ = writeln!(out, "To launch into play, run:\n  {}", self.launch);
        out
    }
}

impl Pretty for crate::install::UninstallReport {
    fn pretty(&self, _color: bool) -> String {
        let Some(binary) = &self.binary else {
            return "nothing removed\n".to_string();
        };
        let mut out = format!("removed {}\n", binary.display());
        if let Some(unpath) = &self.unpath {
            let _ = writeln!(
                out,
                "removed {} from $PATH in {}",
                unpath.location, unpath.profile
            );
        }
        for folder in &self.folders {
            let _ = writeln!(out, "removed {}", folder.display());
        }
        out
    }
}

impl Pretty for crate::update::Outcome {
    fn pretty(&self, _color: bool) -> String {
        use crate::update::Outcome;
        match self {
            Outcome::Current { version } => format!("synth {version} is current\n"),
            Outcome::Installed { from, to, .. } => format!("synth {from} -> {to}\n"),
            Outcome::Checked { to, path } => {
                format!("synth {to} verified; would replace {}\n", path.display())
            }
        }
    }
}

/// Diagnostics from `least` up to below `warn`; warnings go to stderr,
/// drawn by [`super::snippet`], and every one is in the data.
fn quiet(
    diagnostics: &[DiagnosticReport],
    least: Severity,
) -> impl Iterator<Item = &DiagnosticReport> {
    diagnostics
        .iter()
        .filter(move |d| (least..Severity::Warn).contains(&d.severity))
}

#[cfg(test)]
mod tests;
