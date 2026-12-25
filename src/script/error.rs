/// What is wrong with a table converted to a spec.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum SpecProblem {
    #[error("expected a table")]
    NotATable,
    #[error("`{field}` is missing or not a {expected}")]
    Entry {
        field: String,
        expected: &'static str,
    },
    #[error("unknown field `{field}`; expected one of {}", .expected.join(", "))]
    UnknownField {
        field: String,
        expected: Vec<&'static str>,
    },
    #[error("`waveforms` is empty; give at least one")]
    NoWaveforms,
    #[error("`waveforms` holds {count}; at most {most}")]
    TooManyWaveforms { count: usize, most: usize },
    #[error("unknown kind `{kind}`; build it with daw.filter")]
    FilterKind { kind: String },
    #[error("`cutoff` must be positive Hz, got {hz}")]
    Cutoff { hz: f64 },
    #[error("`resonance` must be 0 to 1, got {value}")]
    Resonance { value: f64 },
    #[error("`gain` must be finite dB, got {db}")]
    Gain { db: f64 },
}

/// Why a scene failed to load, without where: [`Error`] holds the place.
#[derive(Debug, Clone, thiserror::Error)]
#[non_exhaustive]
pub enum ErrorKind {
    #[error("unknown field `{field}`; expected one of {}", .expected.join(", "))]
    UnknownField {
        field: String,
        expected: Vec<&'static str>,
    },

    /// The field is the last segment of the error's path.
    #[error("is missing")]
    MissingField,

    /// The field is the last segment of the error's path.
    #[error("must be {expected}, got {got}")]
    WrongType { expected: &'static str, got: String },

    /// The field is the last segment of the error's path.
    #[error("is {value}; must be {bound}")]
    OutOfRange { value: f64, bound: String },

    #[error("expected {}, got {} made at {at}", article(expected), article(got))]
    WrongKind {
        expected: &'static str,
        got: String,
        at: String,
    },

    #[error(
        "expected {}, got a plain table; build it with {}",
        article(expected),
        constructor(expected)
    )]
    PlainTable { expected: &'static str },

    #[error("expected {}, got a {got}", article(expected))]
    NotATable {
        expected: &'static str,
        got: &'static str,
    },

    #[error(
        "a file must return daw.scene({{…}}), got {} made at {at}",
        article(got)
    )]
    RootKind { got: String, at: String },

    #[error("a file must return daw.scene({{…}}), got a plain table")]
    RootPlainTable,

    #[error(
        "a file in {folder}/ must return {}, got {}",
        article(expected),
        article(got)
    )]
    FileKind {
        folder: &'static str,
        expected: &'static str,
        got: String,
    },

    #[error("is a list, so `{key}` names nothing")]
    NotAList { key: String },

    #[error("contains itself; a scene cannot hold a cycle")]
    Cycle,

    /// Lua's message follows as the source, as context would add it.
    #[error("{what}")]
    Convert {
        what: &'static str,
        #[source]
        source: mlua::Error,
    },

    #[error("unknown key '{key}'")]
    UnknownKey { key: String },

    #[error("input lists {count} keyboards; a scene plays from one")]
    Keyboards { count: usize },

    #[error("show is keyed by {got}; each key must be an instrument the scene plays")]
    ShowKey { got: String },

    #[error("show holds {got}; each value must be a list of daw.monitor values, as {{ daw.monitor.gain }}")]
    ShowMonitor { got: String },

    #[error("device name is empty; it must be the name the device reports")]
    DeviceName,

    #[error("keyboard.stop must name at least one key to silence with")]
    NoStopKey,

    #[error("keyboard.quit and keyboard.quit_now must name at least one key between them")]
    NoQuitKey,

    #[error("keyboard.{first} and keyboard.{second} both bind {key}")]
    KeyBoundTwice {
        key: String,
        first: &'static str,
        second: &'static str,
    },

    #[error("keyboard.layout plays note {note} on '{key}', which keyboard.{what} also binds")]
    KeyConflict {
        what: &'static str,
        key: char,
        note: u8,
    },

    #[error("keyboard.layout.notes: key '{key}' must be one character")]
    NoteKey { key: String },

    #[error("keyboard.layout.notes['{key}'] is {value}; must be a whole number 0 to 127")]
    NoteRange { key: String, value: f64 },

    #[error("ratios has {count}; needs the root and the period at least")]
    TemperamentSteps { count: usize },

    #[error("ratios starts at {ratio}; the root's ratio is 1")]
    TemperamentRoot { ratio: f64 },

    #[error("tuning gives {} Hz for note {note}; must be positive and finite", hz_shown(*hz))]
    TuningHz { note: u8, hz: f64 },

    #[error("{problem}")]
    FrequencyDepth { problem: &'static str },

    #[error("lfo wave must return a number for every phase")]
    LfoWave {
        #[source]
        source: mlua::Error,
    },

    #[error("waveform must return a number for every phase")]
    Waveform {
        #[source]
        source: mlua::Error,
    },

    #[error("osc waveforms[{index}] must return a number for every phase")]
    Wave {
        index: usize,
        #[source]
        source: mlua::Error,
    },

    #[error(
        "osc slopes[{index}] returned a function, not a number: a curve \
         constructor needs its (), as in daw.slope.exponential(2)"
    )]
    SlopeUncalled { index: usize },

    #[error("osc slopes[{index}] must return a number from 0 to 1, got {got}")]
    SlopeType { index: usize, got: &'static str },

    #[error("osc slopes[{index}] returned {value} at t = {t}; must be a number from 0 to 1")]
    SlopeNotFinite { index: usize, value: f64, t: f64 },

    #[error(
        "envelope.{field} returned a function, not a number: a curve \
         constructor needs its (), as in daw.slope.exponential(2)"
    )]
    CurveUncalled { field: &'static str },

    #[error("envelope.{field} must return a number from 0 to 1, got {got}")]
    CurveType {
        field: &'static str,
        got: &'static str,
    },

    #[error("envelope.{field} returned {value} at t = {t}; must be a number from 0 to 1")]
    CurveNotFinite {
        field: &'static str,
        value: f64,
        t: f64,
    },

    #[error(transparent)]
    Instrument(#[from] crate::spec::InstrumentError),

    #[error(transparent)]
    Freqs(#[from] crate::spec::FreqsError),

    /// A bare name with no scene in `custom`, the scene folder, which
    /// holds `have`.
    #[error("no scene {name}")]
    NoScene {
        name: String,
        custom: std::path::PathBuf,
        have: Vec<String>,
    },

    #[error("{name} is settings.lua, not a scene: `dawesome edit settings` opens it")]
    ReservedScene { name: String },

    /// A name with no file at any path it could be. `have` is what its
    /// folder in the home folder holds, when there is one, and `error` the
    /// OS's word on the read that failed.
    #[error("no file {}", name_shown(name))]
    NoHomeFile {
        name: String,
        looked: Vec<std::path::PathBuf>,
        have: Option<Vec<String>>,
        error: Option<String>,
    },

    /// A `daw.dsp` file that cannot run on the audio thread. One whose
    /// Lua fails is a `Runtime` instead.
    #[error("effect {file} {problem}")]
    Effect {
        file: String,
        problem: EffectProblem,
    },

    /// A name a folder has no file for; `stock` is the stock file
    /// it would be, when there is one.
    #[error("no {kind} '{name}' in {kind}/")]
    NoFile {
        kind: String,
        name: String,
        have: Vec<String>,
        stock: Option<String>,
    },

    /// A file in a folder whose name a builder's own field takes, as
    /// `tuning/equal.lua` behind `daw.tuning.equal`.
    #[error("{file} is never read: daw.{value}.{name} is the builder's; rename the file")]
    ShadowedFile {
        file: String,
        value: String,
        name: String,
    },

    /// A stock file the home folder no longer holds, and what needed it.
    #[error("{file} is missing: {why}")]
    StockMissing { file: String, why: String },

    /// The source is shared so `Error` stays `Clone`.
    #[error("{action} {}", crate::diagnostic::path_shown(path))]
    Io {
        action: &'static str,
        path: std::path::PathBuf,
        #[source]
        source: std::sync::Arc<std::io::Error>,
    },

    #[error("must return a table, got {got}")]
    ReturnNotATable { got: &'static str },

    #[error("running {name}")]
    Run {
        name: String,
        #[source]
        source: mlua::Error,
    },

    #[error("DAWESOME_HOME starts with ~/, but there is no home directory")]
    DawesomeHomeNoHome,

    #[error("DAWESOME_HOME is {value:?}; must be absolute or start with ~/")]
    DawesomeHomeRelative { value: String },

    #[error("{name}: version is {version:?}; must be MAJOR.MINOR.PATCH")]
    ConfigVersion { name: String, version: String },

    /// A file from a newer release, which this one does not read or rewrite.
    #[error("settings.lua is from dawesome {file}; this is {running}: run dawesome update")]
    ConfigNewer { file: String, running: String },

    /// An older file that fails to load.
    #[error("{name} is out of date; `dawesome edit --sync` adds the newer options")]
    ConfigOutdated {
        name: String,
        #[source]
        source: Box<Error>,
    },

    /// Two settings each in bounds, but in the wrong order.
    #[error("`{low}` is {low_value}, `{high}` is {high_value}; `{low}` must be below `{high}`")]
    ConfigOrder {
        low: &'static str,
        low_value: f64,
        high: &'static str,
        high_value: f64,
    },

    /// The source is shared so `Error` stays `Clone`.
    #[error("reading {name} as JSON")]
    Json {
        name: String,
        #[source]
        source: std::sync::Arc<serde_json::Error>,
    },

    #[error("{name}: must be an object whose `workspace.library` is a list")]
    Luarc { name: String },

    #[error("{} is {size}; must be at most buffer.max, {max}", given(*origin))]
    BufferSize {
        size: u32,
        max: u32,
        origin: super::BufferOrigin,
    },

    #[error(
        "{} is {value:?}; must be frames, a whole number",
        crate::env::DAWESOME_BUFFER
    )]
    BufferEnv { value: String },

    #[error("settings.lua: tui.spectrum.size is {size}; must be a power of two")]
    SpectrumSize { size: usize },

    #[error("settings.lua: {field} holds {got}; must be a list of daw.monitor values, as {{ daw.monitor.gain, daw.monitor.oscilloscope }}")]
    MonitorShow { field: String, got: String },

    #[error("settings.lua: {field} is {got}; must be a color name such as \"yellow\", an index 0 to 255, or \"#rrggbb\"")]
    UnknownColor { field: String, got: String },

    #[error("theme/{theme}.lua: {key} is {got}; must be a color name such as \"yellow\", an index 0 to 255, or \"#rrggbb\"")]
    ThemeColor {
        theme: String,
        key: String,
        got: String,
    },

    #[error("settings.lua: log.level is {level}; must be one of {expected}")]
    UnknownLevel { level: String, expected: String },

    #[error("{what} is not callable")]
    NotCallable { what: &'static str },

    #[error("'{name}' is not a module name: use letters, digits, `_` and `-`, separated by dots")]
    ModuleName { name: String },

    #[error("undefined variable '{name}'")]
    UndefinedVariable { name: String },

    #[error("assigning global '{name}'; declare it with `local {name}`")]
    AssigningGlobal { name: String },

    #[error("dawesome has no module '{name}'")]
    NoBuiltIn { name: String },

    /// `tried` is each path looked for, and `stock` the stock file, when
    /// there is no home folder and the binary has none by that name.
    #[error("module '{name}' not found:{}{}", tried_text(.tried), stock_text(.stock))]
    NoModule {
        name: String,
        tried: Vec<std::path::PathBuf>,
        stock: Option<String>,
    },

    /// A table that does not convert to the spec `to`.
    #[error("error converting Lua {from} to {to} ({problem})")]
    Spec {
        from: &'static str,
        to: String,
        problem: SpecProblem,
    },

    /// Lua's own message already says what failed, so it is shown as is.
    #[error(transparent)]
    Lua(mlua::Error),

    /// A Lua error raised in user Lua, such as by `error()`, placed at the
    /// line Lua names. `traceback` holds the frames in user Lua other than
    /// that line, innermost first.
    #[error("{message}")]
    Runtime {
        message: String,
        traceback: Vec<Frame>,
    },

    /// Raised by stock Lua, placed at the scene line that called it.
    /// `traceback` is as [`ErrorKind::Runtime`]'s.
    #[error("{fault}")]
    Fault {
        fault: super::LuaFault,
        traceback: Vec<Frame>,
    },
}

/// Why a scene failed to load, and where: [`Error::kind`] is what a
/// caller matches on, [`Error::path`] and [`Error::at`] place it.
#[derive(Debug, Clone)]
pub struct Error {
    // boxed so a `Result` carrying it stays small
    kind: Box<ErrorKind>,
    path: Vec<PathSegment>,
    /// where each segment's value was made, beside `path`
    made: Vec<Option<At>>,
    at: Option<At>,
    /// what the scene warned of before it failed
    before: Option<Box<Before>>,
}

/// What a scene logged and fell back on before it failed, so the error is
/// drawn with them.
#[derive(Debug, Clone, Default)]
struct Before {
    logged: Vec<crate::spec::Diagnostic>,
    fell_back: Vec<String>,
}

/// One step from the scene to the value an error is about.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PathSegment {
    /// an instrument, by its label in reports
    Instrument(String),
    /// a field, or a value named by its kind, such as `envelope`
    Field(String),
    /// a list entry, counted from 1 as Lua counts
    Index(usize),
}

/// Where a constructor made a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct At {
    pub file: String,
    /// none for a module's own return, placed by its file alone
    pub line: Option<u32>,
}

impl At {
    /// `file:line` as a constructor stamps it, or a bare file.
    pub fn parse(at: &str) -> Self {
        match at.rsplit_once(':') {
            Some((file, line)) => match line.parse() {
                Ok(line) => Self {
                    file: file.to_string(),
                    line: Some(line),
                },
                Err(_) => Self {
                    file: at.to_string(),
                    line: None,
                },
            },
            None => Self {
                file: at.to_string(),
                line: None,
            },
        }
    }
}

impl std::fmt::Display for At {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.line {
            Some(line) => write!(f, "{}:{line}", self.file),
            None => write!(f, "{}", self.file),
        }
    }
}

impl Error {
    pub fn kind(&self) -> &ErrorKind {
        &self.kind
    }

    /// What the scene passed to `daw.log` before it failed.
    pub fn logged(&self) -> &[crate::spec::Diagnostic] {
        self.before.as_ref().map_or(&[], |before| &before.logged)
    }

    /// The stock files whose built-in copies stood in before it failed.
    pub fn fell_back(&self) -> &[String] {
        self.before.as_ref().map_or(&[], |before| &before.fell_back)
    }

    /// The error, after the scene logged `logged` and fell back on
    /// `fell_back`.
    pub(super) fn after(
        mut self,
        logged: Vec<crate::spec::Diagnostic>,
        fell_back: Vec<String>,
    ) -> Self {
        if !logged.is_empty() || !fell_back.is_empty() {
            self.before = Some(Box::new(Before { logged, fell_back }));
        }
        self
    }

    /// From the outermost segment in, such as instrument `lead`, then
    /// field `envelope`.
    pub fn path(&self) -> &[PathSegment] {
        &self.path
    }

    /// Where the value the error is about was made.
    pub fn at(&self) -> Option<&At> {
        self.at.as_ref()
    }

    /// Each segment whose value a constructor made, outermost first, with
    /// the path up to and including it.
    pub fn places(&self) -> impl Iterator<Item = (&[PathSegment], &At)> {
        self.made
            .iter()
            .enumerate()
            .filter_map(|(i, at)| Some((&self.path[..=i], at.as_ref()?)))
    }

    /// The error under `segment`, which holds what it was about.
    pub(super) fn within(self, segment: PathSegment) -> Self {
        self.within_made(segment, None)
    }

    /// The error under `segment`, whose value was made at `at`.
    pub(super) fn within_made(mut self, segment: PathSegment, at: Option<&str>) -> Self {
        self.path.insert(0, segment);
        self.made.insert(0, at.map(At::parse));
        self
    }

    /// The error inside the instrument `label` made at `at`. The label
    /// stands for the `instrument` a check names the table by.
    pub(super) fn in_instrument(mut self, label: String, at: Option<&str>) -> Self {
        if let Some(PathSegment::Field(name)) = self.path.first() {
            if name == "instrument" {
                self.path.remove(0);
                self.made.remove(0);
            }
        }
        self.within_made(PathSegment::Instrument(label), at)
            .made_at(at)
    }

    /// `kind` about the value `name` names, as a schema names it: a
    /// leading `settings.lua` is the file, and the rest are fields, so
    /// `settings.lua tui source` is `tui.source` in settings.lua. A value a
    /// constructor `made` is placed there instead.
    pub(super) fn named(kind: ErrorKind, name: &str, made: Option<&str>) -> Self {
        let mut words = name.split(' ').peekable();
        let file = words.next_if_eq(&"settings.lua");
        let mut error = Self::from(kind);
        error.path = words
            .flat_map(|word| word.split('.'))
            .map(|field| PathSegment::Field(field.to_string()))
            .collect();
        error.made = vec![None; error.path.len()];
        if let Some(last) = error.made.last_mut() {
            *last = made.map(At::parse);
        }
        error.at = made.or(file).map(At::parse);
        error
    }

    /// The error about `segment`, inside what it was about.
    pub(super) fn under(mut self, segment: PathSegment) -> Self {
        self.path.push(segment);
        self.made.push(None);
        self
    }

    /// The error placed at `at`, unless it is placed already.
    pub(super) fn made_at(mut self, at: Option<&str>) -> Self {
        if self.at.is_none() {
            self.at = at.map(At::parse);
        }
        self
    }

    /// The error with each place named by a chunk name given back as the
    /// path `path` maps it to.
    pub(super) fn resolved(mut self, path: impl Fn(&str) -> Option<String>) -> Self {
        let whole = |at: &mut At| {
            if let Some(full) = path(&at.file) {
                at.file = full;
            }
        };
        self.at.iter_mut().for_each(whole);
        self.made.iter_mut().flatten().for_each(whole);
        if let ErrorKind::Runtime { traceback, .. } | ErrorKind::Fault { traceback, .. } =
            &mut *self.kind
        {
            traceback.iter_mut().for_each(|frame| whole(&mut frame.at));
        }
        self
    }

    pub(super) fn io(action: &'static str, path: &std::path::Path, source: std::io::Error) -> Self {
        ErrorKind::Io {
            action,
            path: path.to_path_buf(),
            source: source.into(),
        }
        .into()
    }
}

/// Why a `daw.dsp` file is not an effect, its Lua aside.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum EffectProblem {
    /// `daw.dsp` was not called from a file on disk
    #[error("is not a file; an effect is the one thing its file returns")]
    Unreadable,
    #[error("was still setting up after a second")]
    Slow,
    #[error("cannot run: the JIT would not turn off")]
    JitOn,
}

impl EffectProblem {
    /// For the log, which carries no enums.
    pub fn name(self) -> &'static str {
        match self {
            Self::Unreadable => "unreadable",
            Self::Slow => "slow",
            Self::JitOn => "jit_on",
        }
    }
}

impl ErrorKind {
    /// What to do about it, one step a line.
    pub fn help(&self) -> Vec<String> {
        match self {
            Self::StockMissing { .. } => vec![stock_help()],
            Self::NoFile {
                kind, have, stock, ..
            } => {
                let mut help: Vec<String> = stock.iter().map(|_| stock_help()).collect();
                help.push(match have.is_empty() {
                    true => restore_all(kind),
                    false => format!("have {}", have.join(", ")),
                });
                help
            }
            Self::NoScene { name, custom, have } if have.is_empty() => {
                let file = std::path::Path::new(name).with_extension("lua");
                vec![looked_in(&[custom.join(file)]), restore_all("scene")]
            }
            Self::NoScene { have, .. } => vec![format!("have {}", have.join(", "))],
            Self::NoHomeFile {
                name, looked, have, ..
            } => {
                let mut help = vec![looked_in(looked)];
                match have {
                    Some(have) if have.is_empty() => {
                        let folder = std::path::Path::new(name)
                            .parent()
                            .map(|folder| folder.display().to_string())
                            .unwrap_or_default();
                        help.push(restore_all(&folder));
                    }
                    Some(have) => help.push(format!("have {}", have.join(", "))),
                    None => {}
                }
                help
            }
            _ => Vec::new(),
        }
    }
}

/// The command that brings the home folder up to date, adding every
/// missing stock file.
pub const SYNC: &str = "dawesome edit --sync";

fn stock_help() -> String {
    format!("{SYNC} (adds it back)")
}

/// `name` as typed, or in the drawn form when it is a whole path.
fn name_shown(name: &str) -> String {
    let path = std::path::Path::new(name);
    match path.is_absolute() {
        true => crate::diagnostic::path_shown(path),
        false => name.to_string(),
    }
}

/// `looked in ~/a.lua, ~/a`.
fn looked_in(paths: &[std::path::PathBuf]) -> String {
    let shown: Vec<String> = paths
        .iter()
        .map(|path| crate::diagnostic::path_shown(path))
        .collect();
    format!("looked in {}", shown.join(", "))
}

/// The command that adds the stock files to an empty `folder`.
fn restore_all(folder: &str) -> String {
    format!("{SYNC} (your {folder} folder is empty)")
}

fn tried_text(tried: &[std::path::PathBuf]) -> String {
    tried
        .iter()
        .map(|path| format!("\n\tno file '{}'", path.display()))
        .collect()
}

fn stock_text(stock: &Option<String>) -> String {
    stock
        .as_ref()
        .map(|file| format!("\n\tno stock file '{file}'"))
        .unwrap_or_default()
}

/// The command that writes the stock file `file` back.
pub fn restore(file: &str) -> String {
    format!(
        "dawesome edit --restore {}",
        file.strip_suffix(".lua").unwrap_or(file)
    )
}

impl From<ErrorKind> for Error {
    fn from(kind: ErrorKind) -> Self {
        Self {
            kind: Box::new(kind),
            path: Vec::new(),
            made: Vec::new(),
            at: None,
            before: None,
        }
    }
}

impl From<crate::spec::InstrumentError> for Error {
    fn from(error: crate::spec::InstrumentError) -> Self {
        ErrorKind::from(error).into()
    }
}

impl From<crate::spec::FreqsError> for Error {
    fn from(error: crate::spec::FreqsError) -> Self {
        ErrorKind::from(error).into()
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.kind.source()
    }
}

/// `instrument `lead` (lick.lua:4): envelope: …`; the place leads, then
/// the kind's own text.
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.write(f, true)
    }
}

/// [`Error::unplaced`].
struct Unplaced<'a>(&'a Error);

impl std::fmt::Display for Unplaced<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.write(f, false)
    }
}

impl Error {
    /// The message without `at`, for a renderer that shows the place
    /// itself, as beside a snippet of the line.
    pub fn unplaced(&self) -> String {
        Unplaced(self).to_string()
    }

    fn write(&self, f: &mut std::fmt::Formatter<'_>, placed: bool) -> std::fmt::Result {
        let label = self.path.iter().find_map(|segment| match segment {
            PathSegment::Instrument(label) => Some(label),
            _ => None,
        });
        // an unnamed instrument is labelled by its line already
        let at = self
            .at
            .as_ref()
            .filter(|_| placed)
            .map(At::to_string)
            .filter(|at| Some(at) != label);
        match (label, at) {
            (Some(label), Some(at)) => write!(f, "instrument `{label}` ({at}): ")?,
            (Some(label), None) => write!(f, "instrument `{label}`: ")?,
            (None, Some(at)) => write!(f, "{at}: ")?,
            (None, None) => {}
        }
        let place = path_text(&self.path);
        match &*self.kind {
            ErrorKind::NotAList { key } => write!(
                f,
                "{place} is a list, so `{key}` names nothing; write {place} = {{ a, b }}"
            ),
            kind @ (ErrorKind::Cycle
            | ErrorKind::ReturnNotATable { .. }
            | ErrorKind::MissingField
            | ErrorKind::WrongType { .. }
            | ErrorKind::OutOfRange { .. }) => {
                let subject = if place.is_empty() {
                    "the scene"
                } else {
                    &place
                };
                write!(f, "{subject} {kind}")
            }
            kind if place.is_empty() => write!(f, "{kind}"),
            kind => write!(f, "{place}: {kind}"),
        }?;
        match &*self.kind {
            ErrorKind::Runtime { traceback, .. } | ErrorKind::Fault { traceback, .. }
                if placed && !traceback.is_empty() =>
            {
                write!(f, "\n{TRACEBACK}")?;
                for frame in traceback {
                    write!(f, "\n\t{}: {}", frame.at, frame.function)?;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

/// `play[1].steps`: every segment but the instrument, which leads apart.
pub fn path_text(path: &[PathSegment]) -> String {
    let mut shown = String::new();
    for segment in path {
        match segment {
            PathSegment::Instrument(_) => {}
            PathSegment::Field(name) if shown.is_empty() => shown.push_str(name),
            PathSegment::Field(name) => {
                shown.push('.');
                shown.push_str(name);
            }
            PathSegment::Index(index) => shown.push_str(&format!("[{index}]")),
        }
    }
    shown
}

impl From<mlua::Error> for Error {
    /// `FromLua` can only fail with an `mlua::Error`, so a check there
    /// crosses as an external error. Only a bare wrapper is unwrapped:
    /// a callback's traceback is part of its message.
    fn from(error: mlua::Error) -> Self {
        if let Some(inner) = external(&error) {
            return with_traceback(inner.clone(), &error);
        }
        let error = trimmed(error);
        match runtime(&error) {
            Some((at, message, traceback)) => {
                let mut runtime: Error = ErrorKind::Runtime { message, traceback }.into();
                runtime.at = Some(at);
                runtime
            }
            None => ErrorKind::Lua(error).into(),
        }
    }
}

/// The `Error` a Rust callback raised, however deep in Lua it surfaced.
pub(super) fn external(error: &mlua::Error) -> Option<&Error> {
    match error {
        mlua::Error::ExternalError(external) => external.downcast_ref::<Error>(),
        mlua::Error::CallbackError { cause, .. } | mlua::Error::WithContext { cause, .. } => {
            external(cause)
        }
        _ => None,
    }
}

/// A fault with the scene frames of the callback traceback it crossed,
/// as a runtime error keeps them; any other error as it is.
fn with_traceback(mut inner: Error, error: &mlua::Error) -> Error {
    let at = inner.at.clone();
    if let ErrorKind::Fault { traceback, .. } = &mut *inner.kind {
        if let Some(text) = callback_traceback(error) {
            *traceback = trim(text)
                .lines()
                .filter_map(frame)
                .filter(|frame| Some(&frame.at) != at.as_ref())
                .collect();
        }
    }
    inner
}

/// The traceback of the callback that raised an external error.
fn callback_traceback(error: &mlua::Error) -> Option<&str> {
    match error {
        mlua::Error::CallbackError { traceback, cause } => {
            callback_traceback(cause).or(Some(traceback.as_str()))
        }
        mlua::Error::WithContext { cause, .. } => callback_traceback(cause),
        _ => None,
    }
}

/// One frame of a Lua traceback in user Lua.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub at: At,
    /// as Lua names it, such as `in local 'check'` or `in main chunk`
    pub function: String,
}

/// Where a runtime error was raised, its message, and the rest of its
/// traceback, when Lua's text names a line.
fn runtime(error: &mlua::Error) -> Option<(At, String, Vec<Frame>)> {
    let (text, outer) = match error {
        mlua::Error::RuntimeError(text) => (text.as_str(), ""),
        mlua::Error::CallbackError { traceback, cause } => match &**cause {
            mlua::Error::RuntimeError(text) => (text.as_str(), traceback.as_str()),
            _ => return None,
        },
        _ => return None,
    };
    let (head, frames) = match text.split_once(TRACEBACK) {
        Some((head, frames)) => (head.trim_end(), frames),
        None => (text, ""),
    };
    let (at, message) = placed(head)?;
    let traceback = frames
        .lines()
        .chain(outer.lines())
        .filter_map(frame)
        .filter(|frame| frame.at != at)
        .collect();
    Some((at, message.to_string(), traceback))
}

/// `file:line: message` split at the first `:line: `.
fn placed(text: &str) -> Option<(At, &str)> {
    for (colon, _) in text.match_indices(':') {
        let rest = &text[colon + 1..];
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if digits == 0 {
            continue;
        }
        if let Some(message) = rest[digits..].strip_prefix(": ") {
            let line = rest[..digits].parse().ok()?;
            let file = text[..colon].to_string();
            return Some((
                At {
                    file,
                    line: Some(line),
                },
                message,
            ));
        }
    }
    None
}

/// `\tfile:line: in main chunk` as a frame.
fn frame(line: &str) -> Option<Frame> {
    let (at, function) = placed(line.trim_start())?;
    Some(Frame {
        at,
        function: function.to_string(),
    })
}

/// `error` with its traceback cut to frames in user Lua: a frame in C or
/// in an embedded module names nothing a scene author can change.
pub(super) fn trimmed(error: mlua::Error) -> mlua::Error {
    match error {
        mlua::Error::RuntimeError(message) => mlua::Error::RuntimeError(trim(&message)),
        mlua::Error::CallbackError { traceback, cause } => mlua::Error::CallbackError {
            traceback: trim(&traceback),
            cause: std::sync::Arc::new(trimmed((*cause).clone())),
        },
        mlua::Error::WithContext { context, cause } => mlua::Error::WithContext {
            context,
            cause: std::sync::Arc::new(trimmed((*cause).clone())),
        },
        other => other,
    }
}

const TRACEBACK: &str = "stack traceback:";

/// `text` with internal frames dropped from its traceback, and the
/// traceback dropped whole when no frame is left.
fn trim(text: &str) -> String {
    let (head, frames) = match text.strip_prefix(TRACEBACK) {
        Some(frames) => ("", frames),
        None => match text.split_once(&format!("\n{TRACEBACK}")) {
            Some(split) => split,
            None => return text.to_string(),
        },
    };
    let kept: Vec<&str> = frames
        .lines()
        .filter(|line| !line.trim().is_empty() && !internal(line.trim_start()))
        .collect();
    if kept.is_empty() {
        return head.to_string();
    }
    let sep = if head.is_empty() { "" } else { "\n" };
    format!("{head}{sep}{TRACEBACK}\n{}", kept.join("\n"))
}

/// Whether a traceback frame is in C (Rust callbacks included) or in an
/// embedded module.
fn internal(frame: &str) -> bool {
    frame.starts_with("[C]")
        || frame.starts_with(&format!("[string \"{}\"]", super::LOADING))
        || super::MODULES
            .iter()
            .any(|(module, _)| frame.starts_with(&format!("[string \"{module}\"]")))
}

/// `an envelope`, `a keyboard`.
/// Where a buffer size was given, as the user wrote it.
fn given(origin: super::BufferOrigin) -> &'static str {
    match origin {
        super::BufferOrigin::Flag => "--buffer",
        super::BufferOrigin::Env => crate::env::DAWESOME_BUFFER,
        super::BufferOrigin::Settings => "settings.lua: buffer.size",
    }
}

fn article(kind: &str) -> String {
    match kind.chars().next() {
        Some('a' | 'e' | 'i' | 'o' | 'u') => format!("an {kind}"),
        _ => format!("a {kind}"),
    }
}

/// How to build a value of `kind`, for an error about an untagged table.
pub(super) fn constructor(kind: &str) -> String {
    match kind {
        // filters have one constructor per type
        "filter" => "daw.filter.lowpass({…}) or another daw.filter constructor".to_string(),
        "input" => "daw.input.keyboard({…}) or daw.input.midi({…})".to_string(),
        "keyboard" | "midi" => format!("daw.input.{kind}({{…}})"),
        "device" => "daw.input.midi.device({ name = … })".to_string(),
        other => format!("daw.{other}({{…}})"),
    }
}

/// Exponent form only where plain digits would run on.
fn hz_shown(hz: f64) -> String {
    if hz.abs() >= 1e9 {
        format!("{hz:e}")
    } else {
        format!("{hz}")
    }
}
