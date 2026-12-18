//! `settings.lua`: settings for the machine, read once at startup from
//! the home folder.

use std::collections::BTreeMap;
use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::{Error, ErrorKind, PathSegment};

use super::field;
use crate::spec::{
    BakeConfig, Budget, BufferConfig, Config, DefaultsConfig, InputAudioConfig, InputConfig,
    KeyboardDefaults, LogConfig, StreamName, TuiConfig, WatchdogConfig,
};

/// synth's folder under each base directory.
const DIR: &str = "synth";
/// `settings.lua` at the home folder's root.
pub const SETTINGS: &str = "settings.lua";
/// The home folder under the data directory, unless `SYNTH_HOME` moves it.
const CUSTOM: [&str; 1] = [DIR];
/// The debug log under the state directory.
const LOG: [&str; 2] = ["synth", "log.jsonl"];
/// What `synth log` writes, beside the log.
const REPORT: [&str; 2] = ["synth", "report.jsonl"];

/// Where the home folder and the config, data, and state directories
/// are, from the environment. The XDG
/// variables win wherever they are set; otherwise Unix uses the XDG spec's
/// defaults under `HOME`, and Windows, which sets neither, uses `APPDATA`.
/// Values are taken as given so the rules can be tested on any platform.
struct Dirs {
    synth_home: Option<OsString>,
    xdg_config: Option<OsString>,
    xdg_data: Option<OsString>,
    xdg_state: Option<OsString>,
    home: Option<OsString>,
    /// Windows' roaming application data, for config, the home folder, and the log
    appdata: Option<OsString>,
    /// Windows' home, for `~/` when `HOME` is not set
    userprofile: Option<OsString>,
    windows: bool,
}

/// `value` as a path, if it is an absolute one. The XDG spec ignores a
/// relative value, and so does everything else here.
fn absolute(value: &Option<OsString>) -> Option<PathBuf> {
    value
        .as_ref()
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

impl Dirs {
    fn current() -> Self {
        Self {
            synth_home: env::var_os(crate::env::SYNTH_HOME),
            xdg_config: env::var_os(crate::env::XDG_CONFIG_HOME),
            xdg_data: env::var_os(crate::env::XDG_DATA_HOME),
            xdg_state: env::var_os(crate::env::XDG_STATE_HOME),
            home: env::var_os(crate::env::HOME),
            appdata: env::var_os(crate::env::APPDATA),
            userprofile: env::var_os(crate::env::USERPROFILE),
            windows: cfg!(windows),
        }
    }

    /// What `~/` stands for: `HOME`, else on Windows `USERPROFILE`.
    fn home(&self) -> Option<PathBuf> {
        absolute(&self.home).or_else(|| self.windows.then(|| absolute(&self.userprofile)).flatten())
    }

    /// The home folder: `$SYNTH_HOME`, absolute or starting `~/`, else
    /// `synth` under the data directory. `None` when neither is set.
    fn custom(&self) -> Result<Option<PathBuf>, Error> {
        let Some(value) = self.synth_home.as_ref().filter(|value| !value.is_empty()) else {
            return Ok(self.data().map(|dir| under(dir, &CUSTOM)));
        };
        let text = value.to_string_lossy();
        if let Some(rest) = text.strip_prefix("~/") {
            let home = self.home().ok_or(ErrorKind::SynthHomeNoHome)?;
            return Ok(Some(home.join(rest)));
        }
        let path = PathBuf::from(value);
        if !path.is_absolute() {
            return Err(ErrorKind::SynthHomeRelative {
                value: text.into_owned(),
            }
            .into());
        }
        Ok(Some(path))
    }

    /// `$XDG_CONFIG_HOME`, else `~/.config`, or `%APPDATA%` on Windows.
    fn config(&self) -> Option<PathBuf> {
        absolute(&self.xdg_config).or_else(|| match self.windows {
            true => absolute(&self.appdata),
            false => Some(absolute(&self.home)?.join(".config")),
        })
    }

    /// `$XDG_DATA_HOME`, else `~/.local/share`, or `%APPDATA%` on Windows.
    fn data(&self) -> Option<PathBuf> {
        absolute(&self.xdg_data).or_else(|| match self.windows {
            true => absolute(&self.appdata),
            false => Some(absolute(&self.home)?.join(".local").join("share")),
        })
    }

    /// `$XDG_STATE_HOME`, else `~/.local/state`, or `%APPDATA%` on Windows.
    fn state(&self) -> Option<PathBuf> {
        absolute(&self.xdg_state).or_else(|| match self.windows {
            true => absolute(&self.appdata),
            false => Some(absolute(&self.home)?.join(".local").join("state")),
        })
    }
}

fn under(dir: PathBuf, parts: &[&str]) -> PathBuf {
    parts.iter().fold(dir, |dir, part| dir.join(part))
}

/// What `synth edit` writes when there is no file yet: every option
/// commented out at its default.
pub fn template() -> Result<String, Error> {
    write::write(&lua()?, BTreeMap::new(), write::OPTIONS_NAME)
}

/// `source`, a user's file, rebuilt from the template: each value it sets
/// in place of the default, and the template's `version`. Options this
/// version no longer has are dropped, and named in `dropped` whether or
/// not the rebuild then fails. It fails rather than return a file that
/// would load differently.
pub fn rebuild(source: &str, name: &str) -> Result<Rebuilt, Error> {
    let lua = lua()?;
    let user = run(&lua, source, name)?;
    since(&user, name)?;
    let mut dropped = Vec::new();
    write::prune(&write::options(&lua)?, &user, "", &mut dropped)?;
    dropped.sort();
    let text = (|| {
        check(&user)?;
        let mut set = write::values(&lua, &user, name)?;
        set.remove(field::VERSION);
        let rebuilt = write::write(&lua, set, name)?;
        let loaded = resolve(Some((&rebuilt, name)))?;
        if outdated_in(&rebuilt, name)? || loaded != overlaid(&lua, &user)? {
            return Err(ErrorKind::ConfigRebuild {
                name: name.to_string(),
            }
            .into());
        }
        Ok(rebuilt)
    })();
    Ok(Rebuilt { text, dropped })
}

/// A user's file rebuilt from the template.
#[derive(Debug)]
pub struct Rebuilt {
    /// the file, or why it could not be rebuilt
    pub text: Result<String, Error>,
    /// options this version no longer has, by path, sorted
    pub dropped: Vec<String>,
}

/// Reads `settings.lua` from the home folder over the defaults.
/// A missing file, or no folder to look in, is the defaults alone.
pub fn config() -> Result<Config, Error> {
    config_in(&Dirs::current())
}

fn config_in(dirs: &Dirs) -> Result<Config, Error> {
    let custom = dirs.custom()?;
    let user = match custom.as_ref().map(|dir| dir.join(SETTINGS)) {
        Some(path) => read(&path)?.map(|source| (source, path.display().to_string())),
        None => None,
    };
    let mut config = resolve(
        user.as_ref()
            .map(|(source, name)| (source.as_str(), name.as_str())),
    )?;
    config.custom = custom;
    Ok(config)
}

/// Whether the user's `settings.lua` names an older `version` than the
/// built-in one, or none. A missing file is not out of date.
pub fn outdated() -> Result<bool, Error> {
    let Some(path) = settings_path()? else {
        return Ok(false);
    };
    match read(&path)? {
        Some(source) => outdated_in(&source, &path.display().to_string()),
        None => Ok(false),
    }
}

fn outdated_in(source: &str, name: &str) -> Result<bool, Error> {
    let lua = lua()?;
    let since = since(&run(&lua, source, name)?, name)?;
    older(&lua, since.as_ref())
}

/// Whether a file naming `since` is older than the built-in `version`.
fn older(lua: &mlua::Lua, since: Option<&semver::Version>) -> Result<bool, Error> {
    let built_in = version(&built_in(lua)?, write::OPTIONS_NAME)?.ok_or_else(|| {
        Error::from(ErrorKind::MissingField)
            .under(PathSegment::Field(field::VERSION.to_string()))
            .made_at(Some(write::OPTIONS_NAME))
    })?;
    Ok(since.is_none_or(|since| *since < built_in))
}

/// The home folder: `$SYNTH_HOME`, else `$XDG_DATA_HOME/synth`,
/// else `~/.local/share/synth`, or `%APPDATA%\synth` on
/// Windows. `None` when the environment names none.
pub fn custom_folder() -> Result<Option<PathBuf>, Error> {
    Dirs::current().custom()
}

/// Where `config` looks, whether or not a file is there: `settings.lua`
/// at the home folder's root.
pub fn settings_path() -> Result<Option<PathBuf>, Error> {
    Ok(custom_folder()?.map(|dir| dir.join(SETTINGS)))
}

/// Where the log goes: `$XDG_STATE_HOME/synth/log.jsonl`, else
/// `~/.local/state/synth/log.jsonl`, or `%APPDATA%\synth\log.jsonl` on
/// Windows. `None` when the environment names none.
pub fn log_path() -> Option<PathBuf> {
    Dirs::current().state().map(|dir| under(dir, &LOG))
}

/// Where `synth log` writes by default: `report.jsonl` beside the log.
pub fn report_path() -> Option<PathBuf> {
    Dirs::current().state().map(|dir| under(dir, &REPORT))
}

/// Every folder synth writes, each named once: `synth` under the config,
/// data, and state directories, as the paths above resolve them, then the
/// home folder when `SYNTH_HOME` puts it outside them.
/// On Windows the first three are all `%APPDATA%\synth`.
pub fn folders() -> Vec<PathBuf> {
    folders_in(&Dirs::current())
}

fn folders_in(dirs: &Dirs) -> Vec<PathBuf> {
    // config holds only what releases before settings.lua wrote there
    let bases = [dirs.config(), dirs.data(), dirs.state()];
    let mut folders: Vec<PathBuf> = Vec::new();
    for folder in bases.into_iter().flatten().map(|dir| under(dir, &[DIR])) {
        if !folders.contains(&folder) {
            folders.push(folder);
        }
    }
    // a SYNTH_HOME of ~ or above it would take the home folder with it
    let custom = dirs.custom().ok().flatten().filter(|custom| {
        !folders.iter().any(|folder| custom.starts_with(folder))
            && !dirs.home().is_some_and(|home| home.starts_with(custom))
    });
    folders.extend(custom);
    folders
}

/// The LuaLS types of every setting, for the home folder's `.meta.lua`.
pub(super) fn meta() -> Result<String, Error> {
    write::meta(&lua()?)
}

/// The file's source, or `None` when there is no file.
fn read(path: &Path) -> Result<Option<String>, Error> {
    match std::fs::read_to_string(path) {
        Ok(source) => Ok(Some(source)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Error::io("reading", path, error)),
    }
}

/// The defaults, with `user` (source and name) laid over them. Both run in
/// one Lua state.
/// The built-in file's settings alone, for tests elsewhere in the crate.
#[cfg(test)]
pub(crate) fn defaults() -> Config {
    resolve(None).expect("the built-in settings.lua loads")
}

/// `source`, named `name`, over the defaults, for tests elsewhere in
/// the crate.
#[cfg(test)]
pub(crate) fn resolved(source: &str, name: &str) -> Result<Config, Error> {
    resolve(Some((source, name)))
}

/// The built-in file's settings alone, ignoring any user's file.
pub fn built_in_config() -> Result<Config, Error> {
    resolve(None)
}

/// A Lua state to run config files in.
fn lua() -> Result<mlua::Lua, Error> {
    let lua = mlua::Lua::new();
    // settings.lua sees `synth` as every file does, from the built-ins
    // alone, so a custom file cannot change the settings it is read by
    super::lua_register(&lua, None, None)?;
    Ok(lua)
}

fn resolve(user: Option<(&str, &str)>) -> Result<Config, Error> {
    let lua = lua()?;
    let Some((source, name)) = user else {
        return settings(&lua, &built_in(&lua)?);
    };
    let over = run(&lua, source, name)?;
    let since = since(&over, name)?;
    let loaded = check(&over).and_then(|()| overlaid(&lua, &over));
    match loaded {
        Err(error) if older(&lua, since.as_ref())? => Err(ErrorKind::ConfigOutdated {
            name: name.to_string(),
            source: Box::new(error),
        }
        .into()),
        loaded => loaded,
    }
}

/// The defaults with `over`, a checked user table, laid over them.
fn overlaid(lua: &mlua::Lua, over: &mlua::Table) -> Result<Config, Error> {
    let base = built_in(lua)?;
    overlay(&base, over)?;
    settings(lua, &base)
}

/// Every option at its default, checked as a user's file is.
fn built_in(lua: &mlua::Lua) -> Result<mlua::Table, Error> {
    let base = write::defaults(lua, &write::options(lua)?)?;
    check(&base)?;
    Ok(base)
}

/// The `version` a checked table names, if any:
/// MAJOR.MINOR.PATCH, or MAJOR.MINOR.PATCH-beta.N, the forms Cargo.toml's
/// version takes; semver sorts a release after its betas.
fn version(table: &mlua::Table, name: &str) -> Result<Option<semver::Version>, Error> {
    let Some(text) = table.get::<Option<String>>(field::VERSION)? else {
        return Ok(None);
    };
    let beta = |pre: &semver::Prerelease| {
        pre.is_empty()
            || pre
                .strip_prefix("beta.")
                .is_some_and(|n| n.parse::<u64>().is_ok())
    };
    match semver::Version::parse(&text) {
        Ok(version) if version.build.is_empty() && beta(&version.pre) => Ok(Some(version)),
        _ => Err(ErrorKind::ConfigVersion {
            name: name.to_string(),
            version: text,
        }
        .into()),
    }
}

/// The `version` a user's run file names. A version that will not read
/// fails as the schema names it, when the schema does. A file from a newer
/// synth fails before any field is checked: its fields may mean what this
/// release cannot know.
fn since(table: &mlua::Table, name: &str) -> Result<Option<semver::Version>, Error> {
    let since = version(table, name).or_else(|error| {
        check(table)?;
        Err(error)
    })?;
    let running = semver::Version::parse(env!("CARGO_PKG_VERSION")).expect("Cargo's version");
    match since {
        Some(file) if file > running => Err(ErrorKind::ConfigNewer {
            file: file.to_string(),
            running: running.to_string(),
        }
        .into()),
        since => Ok(since),
    }
}

/// Runs a config file for the table it returns, unchecked. Every field is
/// optional, so a user's file is checked on its own terms and names its
/// own mistakes.
fn run(lua: &mlua::Lua, source: &str, name: &str) -> Result<mlua::Table, Error> {
    let returned: mlua::Value = super::sandbox::chunk(lua, source, name)
        .and_then(mlua::chunk::Chunk::eval)
        .map_err(|source| ErrorKind::Run {
            name: name.to_string(),
            source: super::error::trimmed(source),
        })?;
    let mlua::Value::Table(table) = returned else {
        return Err(Error::from(ErrorKind::ReturnNotATable {
            got: returned.type_name(),
        })
        .within(PathSegment::Field(name.to_string())));
    };
    Ok(table)
}

fn check(table: &mlua::Table) -> Result<(), Error> {
    super::schema::CONFIG.check(table, None)?;
    if let Some(input) = table.get::<Option<mlua::Table>>(field::INPUT)? {
        super::schema::CONFIG_INPUT.check(&input, None)?;
        if let Some(audio) = input.get::<Option<mlua::Table>>(field::AUDIO)? {
            super::schema::CONFIG_INPUT_AUDIO.check(&audio, None)?;
        }
        if let Some(keyboard) = input.get::<Option<mlua::Table>>(field::KEYBOARD)? {
            super::schema::CONFIG_KEYBOARD.check(&keyboard, None)?;
        }
    }
    if let Some(buffer) = table.get::<Option<mlua::Table>>(field::BUFFER)? {
        super::schema::CONFIG_BUFFER.check(&buffer, None)?;
    }
    if let Some(watchdog) = table.get::<Option<mlua::Table>>(field::WATCHDOG)? {
        super::schema::CONFIG_WATCHDOG.check(&watchdog, None)?;
    }
    if let Some(log) = table.get::<Option<mlua::Table>>(field::LOG)? {
        super::schema::CONFIG_LOG.check(&log, None)?;
    }
    check_defaults(table)?;
    if let Some(tui) = table.get::<Option<mlua::Table>>(field::TUI)? {
        super::schema::CONFIG_TUI.check(&tui, None)?;
        if let Some(latency) = tui.get::<Option<mlua::Table>>(field::METER_LATENCY)? {
            super::schema::CONFIG_LATENCY.check(&latency, Some(LATENCY))?;
            for stage in STAGES {
                if let Some(budget) = latency.get::<Option<mlua::Table>>(stage)? {
                    super::schema::CONFIG_BUDGET.check(&budget, Some(&stage_name(stage)))?;
                }
            }
        }
        if let Some(fps) = tui.get::<Option<mlua::Table>>(field::METER_FPS)? {
            super::schema::CONFIG_BUDGET.check(&fps, Some(FPS))?;
        }
        if let Some(source) = tui.get::<Option<mlua::Table>>(field::SOURCE)? {
            super::schema::CONFIG_SOURCE.check(&source, None)?;
        }
        if let Some(scope) = tui.get::<Option<mlua::Table>>(field::SCOPE)? {
            super::schema::CONFIG_SCOPE.check(&scope, None)?;
        }
        if let Some(spectrum) = tui.get::<Option<mlua::Table>>(field::SPECTRUM)? {
            super::schema::CONFIG_SPECTRUM.check(&spectrum, None)?;
        }
        if let Some(log) = tui.get::<Option<mlua::Table>>(field::LOG)? {
            super::schema::CONFIG_TUI_LOG.check(&log, None)?;
        }
    }
    Ok(())
}

fn check_defaults(table: &mlua::Table) -> Result<(), Error> {
    use super::schema;
    let groups = [
        (field::SCENE, &schema::CONFIG_SCENE),
        (field::INSTRUMENT, &schema::CONFIG_INSTRUMENT),
        (field::NOTE, &schema::CONFIG_NOTE),
        (field::SEQUENCE, &schema::CONFIG_SEQUENCE),
        (field::LFO, &schema::CONFIG_LFO),
        (field::OSC, &schema::CONFIG_OSC),
        (field::FILTER, &schema::CONFIG_FILTER),
        (field::WAVE_GROUP, &schema::CONFIG_WAVE),
        (field::SLOPE, &schema::CONFIG_SLOPE),
    ];
    for (key, schema) in groups {
        if let Some(group) = table.get::<Option<mlua::Table>>(key)? {
            schema.check(&group, None)?;
        }
    }
    let osc: Option<mlua::Table> = table.get(field::OSC)?;
    if let Some(position_mod) = osc
        .map(|osc| osc.get::<Option<mlua::Table>>(field::POSITION_MOD))
        .transpose()?
        .flatten()
    {
        schema::CONFIG_POSITION_MOD.check(&position_mod, None)?;
    }
    Ok(())
}

/// The constructors' defaults from a checked, complete settings table.
fn constructor_defaults(table: &mlua::Table) -> Result<DefaultsConfig, Error> {
    let group = |key: &str| table.get::<mlua::Table>(key);
    let (note, sequence, filter) = (
        group(field::NOTE)?,
        group(field::SEQUENCE)?,
        group(field::FILTER)?,
    );
    let position_mod: mlua::Table = group(field::OSC)?.get(field::POSITION_MOD)?;
    Ok(DefaultsConfig {
        bpm: group(field::SCENE)?.get(field::BPM_DEFAULT)?,
        voice_count: group(field::INSTRUMENT)?.get(field::VOICE_COUNT_DEFAULT)?,
        note_duration: note.get(field::DURATION_DEFAULT)?,
        note_velocity: note.get(field::VELOCITY_DEFAULT)?,
        sequence_division: sequence.get(field::DIVISION_DEFAULT)?,
        sequence_loop: sequence.get(field::LOOP_DEFAULT)?,
        lfo_rate: group(field::LFO)?.get(field::RATE_DEFAULT)?,
        position_mod_depth: position_mod.get(field::DEPTH_DEFAULT)?,
        filter_resonance: filter.get(field::RESONANCE_DEFAULT)?,
        filter_gain: filter.get(field::GAIN_DEFAULT)?,
        keyboard: keyboard_defaults(&group(field::INPUT)?.get(field::KEYBOARD)?)?,
    })
}

/// What loading bakes in, from a checked, complete settings table.
fn bake(table: &mlua::Table) -> Result<BakeConfig, Error> {
    let group = |key: &str| table.get::<mlua::Table>(key);
    let ms = |group: mlua::Table, key: &str| -> Result<Duration, Error> {
        Ok(Duration::from_secs_f64(group.get::<f64>(key)? / 1000.0))
    };
    Ok(BakeConfig {
        table_size: group(field::WAVE_GROUP)?.get(field::TABLE_SIZE)?,
        curve_points: group(field::SLOPE)?.get(field::POINTS)?,
        steal_glide: ms(group(field::INSTRUMENT)?, field::STEAL_GLIDE)?,
        cutoff_glide: ms(group(field::FILTER)?, field::CUTOFF_GLIDE)?,
    })
}

fn keyboard_defaults(keyboard: &mlua::Table) -> Result<KeyboardDefaults, Error> {
    Ok(KeyboardDefaults {
        velocity: keyboard.get(field::VELOCITY_DEFAULT)?,
        gate: keyboard.get(field::GATE_DEFAULT)?,
        autorepeat_threshold: keyboard.get(field::AUTOREPEAT_THRESHOLD_DEFAULT)?,
        doubletap_threshold: keyboard.get(field::DOUBLETAP_THRESHOLD_DEFAULT)?,
        octave: keyboard.get(field::OCTAVE_DEFAULT)?,
        octave_low: keyboard.get(field::OCTAVE_LOW_DEFAULT)?,
        octave_high: keyboard.get(field::OCTAVE_HIGH_DEFAULT)?,
    })
}

/// Copies each of `over`'s fields onto `base`, merging a nested table
/// field by field rather than replacing it.
fn overlay(base: &mlua::Table, over: &mlua::Table) -> mlua::Result<()> {
    for pair in over.pairs::<mlua::Value, mlua::Value>() {
        let (key, value) = pair?;
        match (base.get::<mlua::Value>(key.clone())?, value) {
            (mlua::Value::Table(inner), mlua::Value::Table(value)) if write::nested(&inner) => {
                overlay(&inner, &value)?;
            }
            (_, value) => base.set(key, value)?,
        }
    }
    Ok(())
}

/// `low` and `high` from `table`, once `low` is known to be below `high`.
/// `what` names the table in the error.
fn ordered(
    table: &mlua::Table,
    what: &str,
    low: &'static str,
    high: &'static str,
) -> Result<(f64, f64), Error> {
    let (low_value, high_value): (f64, f64) = (table.get(low)?, table.get(high)?);
    if low_value >= high_value {
        let order = ErrorKind::ConfigOrder {
            low,
            low_value,
            high,
            high_value,
        };
        return Err(Error::named(order, what, None));
    }
    Ok((low_value, high_value))
}

/// The tables under `tui` and their names, for checks and errors.
const LATENCY: &str = "settings.lua tui meter_latency";
const FPS: &str = "settings.lua tui meter_fps";
const STAGES: [&str; 5] = [
    field::INPUT,
    field::MIDI,
    field::RENDER,
    field::OUTPUT,
    field::TOTAL,
];

fn stage_name(stage: &str) -> String {
    format!("{LATENCY} {stage}")
}

/// A stage's budget, whose warn comes below its danger.
fn budget(latency: &mlua::Table, stage: &str) -> Result<Budget, Error> {
    let table: mlua::Table = latency.get(stage)?;
    let (warn, danger) = ordered(&table, &stage_name(stage), field::WARN, field::DANGER)?;
    Ok(Budget {
        warn: warn as f32,
        danger: danger as f32,
    })
}

/// The stream whose constant on `synth` is `value`, the very table.
fn stream(lua: &mlua::Lua, value: &mlua::Value) -> Result<StreamName, Error> {
    let constant = |stream: StreamName| format!("synth.{}", stream.name());
    for stream in StreamName::ALL {
        let named: mlua::Value =
            super::sandbox::chunk(lua, format!("return {}", constant(stream)), "constant")
                .and_then(mlua::chunk::Chunk::eval)?;
        if named == *value {
            return Ok(stream);
        }
    }
    Err(ErrorKind::UnknownStream {
        stream: match value {
            mlua::Value::String(text) => format!("{:?}", text.to_string_lossy()),
            other => super::schema::shown(other),
        },
        expected: StreamName::ALL.map(constant).join(", "),
    }
    .into())
}

/// The severity whose `synth.log.level` constant is `value`.
fn level(lua: &mlua::Lua, value: &mlua::Value) -> Result<crate::spec::Severity, Error> {
    if let Some(severity) = super::log::level(lua, value)? {
        return Ok(severity);
    }
    use crate::spec::Severity;
    let expected = [
        Severity::Debug,
        Severity::Info,
        Severity::Warn,
        Severity::Error,
    ]
    .map(super::log::constant)
    .join(", ");
    Err(ErrorKind::UnknownLevel {
        level: match value {
            mlua::Value::String(text) => format!("{:?}", text.to_string_lossy()),
            other => super::schema::shown(other),
        },
        expected,
    }
    .into())
}

/// Where `fallback` steps from each size up to `max`, by size: 0 past
/// `max`. Every size, since the platform's size, from which `size = 0`
/// steps, is only known once a stream opens; called here, once, so no Lua
/// runs while playing.
fn steps(max: u32, fallback: &mlua::Function) -> Result<Vec<u32>, Error> {
    let mut steps = vec![0; max as usize + 1];
    for at in 1..=max {
        let next = match fallback.call::<mlua::Value>(at) {
            Ok(next) => next,
            Err(source) => {
                return Err(ErrorKind::BufferFallbackRun {
                    at,
                    source: super::error::trimmed(source),
                }
                .into())
            }
        };
        let number = match next {
            mlua::Value::Integer(n) => n as f64,
            mlua::Value::Number(n) => n,
            ref other => {
                let got = super::schema::shown(other);
                return Err(ErrorKind::BufferFallback { at, got }.into());
            }
        };
        if number > f64::from(max) {
            continue;
        }
        if number.fract() != 0.0 || number <= f64::from(at) {
            let got = number.to_string();
            return Err(ErrorKind::BufferFallback { at, got }.into());
        }
        steps[at as usize] = number as u32;
    }
    Ok(steps)
}

/// The settings from a checked, complete table.
fn settings(lua: &mlua::Lua, table: &mlua::Table) -> Result<Config, Error> {
    let tui: mlua::Table = table.get(field::TUI)?;
    let ms = |key: &str| -> mlua::Result<Duration> {
        Ok(Duration::from_secs_f64(tui.get::<f64>(key)? / 1000.0))
    };
    let latency: mlua::Table = tui.get(field::METER_LATENCY)?;
    let (floor, ceil) = ordered(&latency, LATENCY, field::FLOOR, field::CEIL)?;
    // a frame rate is better higher, so its danger comes below its warn
    let fps: mlua::Table = tui.get(field::METER_FPS)?;
    let log: mlua::Table = table.get(field::LOG)?;
    let input_audio: mlua::Table = table.get::<mlua::Table>(field::INPUT)?.get(field::AUDIO)?;
    let watchdog: mlua::Table = table.get(field::WATCHDOG)?;
    let buffer: mlua::Table = table.get(field::BUFFER)?;
    let frames: u32 = buffer.get(field::SIZE)?;
    let max: u32 = buffer.get(field::MAX)?;
    if frames > max {
        return Err(ErrorKind::BufferSize { size: frames, max }.into());
    }
    let source: mlua::Table = tui.get(field::SOURCE)?;
    let scope: mlua::Table = tui.get(field::SCOPE)?;
    let spectrum: mlua::Table = tui.get(field::SPECTRUM)?;
    let pane: mlua::Table = tui.get(field::LOG)?;
    let size: usize = spectrum.get(field::SIZE)?;
    if !size.is_power_of_two() {
        return Err(ErrorKind::SpectrumSize { size }.into());
    }
    let within = |table: &mlua::Table, key: &str| -> mlua::Result<Duration> {
        Ok(Duration::from_secs_f64(table.get::<f64>(key)? / 1000.0))
    };
    let (fps_danger, fps_warn) = ordered(&fps, FPS, field::DANGER, field::WARN)?;
    Ok(Config {
        buffer: BufferConfig {
            // 0 asks for nothing, the same as leaving it out
            size: Some(frames).filter(|&frames| frames > 0),
            fixed: buffer.get(field::FIXED)?,
            max,
            steps: steps(max, &buffer.get(field::FALLBACK)?)?,
        },
        queue: table.get::<mlua::Table>(field::INPUT)?.get(field::QUEUE)?,
        instruments_warn: table
            .get::<mlua::Table>(field::INSTRUMENT)?
            .get(field::COUNT_WARN)?,
        // the folder the file was read from, filled in by `config_in`
        custom: None,
        index_poll: Duration::from_secs_f64(table.get::<f64>(field::INDEX_POLL)? / 1000.0),
        editor: table
            .get::<String>(field::EDITOR)?
            .split_whitespace()
            .map(str::to_string)
            .collect(),
        input: InputConfig {
            audio: InputAudioConfig {
                channel: input_audio.get(field::CHANNEL)?,
            },
        },
        watchdog: WatchdogConfig {
            threshold: within(&watchdog, field::THRESHOLD_MS)?,
            threshold_buffers: watchdog.get(field::THRESHOLD_BUFFERS)?,
            strict: watchdog.get(field::STRICT)?,
            retry: within(&watchdog, field::RETRY_MS)?,
        },
        tui: TuiConfig {
            poll: ms(field::POLL)?,
            meter_hold: ms(field::METER_HOLD)?,
            meter_fall: ms(field::METER_FALL)?,
            meter_floor_db: tui.get(field::METER_FLOOR)?,
            latency_window: Duration::from_secs_f64(latency.get::<f64>(field::WINDOW)? / 1000.0),
            latency_records: latency.get(field::RECORDS)?,
            latency_floor_ms: floor as f32,
            latency_ceil_ms: ceil as f32,
            input_budget: budget(&latency, field::INPUT)?,
            midi_budget: budget(&latency, field::MIDI)?,
            render_budget: budget(&latency, field::RENDER)?,
            output_budget: budget(&latency, field::OUTPUT)?,
            total_budget: budget(&latency, field::TOTAL)?,
            fps: Budget {
                warn: fps_warn as f32,
                danger: fps_danger as f32,
            },
            faults: tui.get(field::FAULTS)?,
            source_stream: stream(lua, &source.get(field::STREAM)?)?,
            source_channel: source.get(field::CHANNEL)?,
            source_tee: within(&source, field::TEE)?,
            scope_history: within(&scope, field::HISTORY)?,
            scope_cycles: scope.get(field::CYCLES)?,
            spectrum_size: size,
            spectrum_floor_db: spectrum.get(field::FLOOR)?,
            spectrum_height: spectrum.get(field::HEIGHT)?,
            log_rows: pane.get(field::ROWS)?,
            log_queue: pane.get(field::QUEUE)?,
            log_history: pane.get(field::HISTORY)?,
        },
        log: LogConfig {
            level: level(lua, &log.get(field::LEVEL)?)?,
            age_hours: log.get(field::AGE)?,
            size_kb: log.get(field::SIZE)?,
            strict: log.get(field::STRICT)?,
        },
        defaults: constructor_defaults(table)?,
        bake: bake(table)?,
    })
}

mod lacking;
mod luarc;
#[cfg(test)]
mod tests;
mod write;

pub use lacking::{lacking, lacking_now, Lacking};
pub use luarc::{library_line, luarc, Luarc};
