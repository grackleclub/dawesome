//! `settings.lua`: settings for the machine, read once at startup from
//! the home folder.

use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::{Error, ErrorKind, PathSegment};

use super::field;
use crate::spec::{
    BakeConfig, Budget, BufferConfig, BufferOrigin, Config, DefaultsConfig, Fps, InputAudioConfig,
    InputConfig, KeyboardDefaults, LinuxConfig, LogConfig, RealtimeConfig, TuiConfig,
    WatchdogConfig,
};

/// dawesome's folder under each base directory.
const DIR: &str = "dawesome";
/// `settings.lua` at the home folder's root.
pub const SETTINGS: &str = "settings.lua";
/// The home folder under the data directory, unless `DAWESOME_HOME` moves it.
const CUSTOM: [&str; 1] = [DIR];
/// The debug log under the state directory.
const LOG: [&str; 2] = ["dawesome", "log.jsonl"];
/// What `dawesome log` writes, beside the log.
const REPORT: [&str; 2] = ["dawesome", "report.jsonl"];

/// Where the home folder and the config, data, and state directories
/// are, from the environment. The XDG
/// variables win wherever they are set; otherwise Unix uses the XDG spec's
/// defaults under `HOME`, and Windows, which sets neither, uses `APPDATA`.
/// Values are taken as given so the rules can be tested on any platform.
struct Dirs {
    dawesome_home: Option<OsString>,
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
            dawesome_home: env::var_os(crate::env::DAWESOME_HOME),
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

    /// The home folder: `$DAWESOME_HOME`, absolute or starting `~/`, else
    /// `dawesome` under the data directory. `None` when neither is set.
    fn custom(&self) -> Result<Option<PathBuf>, Error> {
        let Some(value) = self
            .dawesome_home
            .as_ref()
            .filter(|value| !value.is_empty())
        else {
            return Ok(self.data().map(|dir| under(dir, &CUSTOM)));
        };
        let text = value.to_string_lossy();
        if let Some(rest) = text.strip_prefix("~/") {
            let home = self.home().ok_or(ErrorKind::DawesomeHomeNoHome)?;
            return Ok(Some(home.join(rest)));
        }
        let path = PathBuf::from(value);
        if !path.is_absolute() {
            return Err(ErrorKind::DawesomeHomeRelative {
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

/// What `dawesome edit` writes when there is no file yet: every option
/// commented out at its default.
pub fn template() -> Result<String, Error> {
    write::write(&lua(None)?, &std::collections::BTreeMap::new())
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
        custom.as_deref(),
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
        Some(source) => outdated_in(
            &source,
            &path.display().to_string(),
            custom_folder()?.as_deref(),
        ),
        None => Ok(false),
    }
}

fn outdated_in(source: &str, name: &str, home: Option<&Path>) -> Result<bool, Error> {
    let lua = lua(home)?;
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

/// `lua/config/options.lua` with each value the home folder's settings.lua
/// sets as that option's default, or why it cannot be written. With no
/// settings.lua the defaults stand.
pub fn promoted() -> Result<Result<String, Refusal>, Error> {
    let home = custom_folder()?;
    let user = match settings_path()? {
        Some(path) => read(&path)?.map(|source| (source, path.display().to_string())),
        None => None,
    };
    match user {
        Some((source, name)) => rewrite::promote(&source, &name, home.as_deref()),
        None => Ok(Ok(source::source(&lua(None)?, &Default::default())?)),
    }
}

/// The home folder: `$DAWESOME_HOME`, else `$XDG_DATA_HOME/dawesome`,
/// else `~/.local/share/dawesome`, or `%APPDATA%\dawesome` on
/// Windows. `None` when the environment names none.
pub fn custom_folder() -> Result<Option<PathBuf>, Error> {
    Dirs::current().custom()
}

/// Where `config` looks, whether or not a file is there: `settings.lua`
/// at the home folder's root.
pub fn settings_path() -> Result<Option<PathBuf>, Error> {
    Ok(custom_folder()?.map(|dir| dir.join(SETTINGS)))
}

/// Where the log goes: `$XDG_STATE_HOME/dawesome/log.jsonl`, else
/// `~/.local/state/dawesome/log.jsonl`, or `%APPDATA%\dawesome\log.jsonl` on
/// Windows. `None` when the environment names none.
pub fn log_path() -> Option<PathBuf> {
    Dirs::current().state().map(|dir| under(dir, &LOG))
}

/// Where `dawesome log` writes by default: `report.jsonl` beside the log.
pub fn report_path() -> Option<PathBuf> {
    Dirs::current().state().map(|dir| under(dir, &REPORT))
}

/// Every folder dawesome writes, each named once: `dawesome` under the config,
/// data, and state directories, as the paths above resolve them, then the
/// home folder when `DAWESOME_HOME` puts it outside them.
/// On Windows the first three are all `%APPDATA%\dawesome`.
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
    // a DAWESOME_HOME of ~ or above it would take the home folder with it
    let custom = dirs.custom().ok().flatten().filter(|custom| {
        !folders.iter().any(|folder| custom.starts_with(folder))
            && !dirs.home().is_some_and(|home| home.starts_with(custom))
    });
    folders.extend(custom);
    folders
}

/// The LuaLS types of every setting, for the home folder's `.meta.lua`.
pub(super) fn meta() -> Result<String, Error> {
    write::meta(&lua(None)?)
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
    resolve(None, None).expect("the built-in settings.lua loads")
}

/// `source`, named `name`, over the defaults, for tests elsewhere in
/// the crate.
#[cfg(test)]
pub(crate) fn resolved(source: &str, name: &str) -> Result<Config, Error> {
    resolve(Some((source, name)), None)
}

/// The built-in file's settings alone, ignoring any user's file.
pub fn built_in_config() -> Result<Config, Error> {
    resolve(None, None)
}

/// A Lua state to run config files in. With `home`, settings.lua sees its
/// files as every file does, so `daw.theme.<name>` is the home's theme.
fn lua(home: Option<&Path>) -> Result<mlua::Lua, Error> {
    let lua = mlua::Lua::new();
    super::lua_register(&lua, None, home.map(Path::to_path_buf))?;
    Ok(lua)
}

fn resolve(user: Option<(&str, &str)>, home: Option<&Path>) -> Result<Config, Error> {
    let lua = lua(home)?;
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

/// The `version` a checked table names, if any: MAJOR.MINOR.PATCH, a
/// release's version.
fn version(table: &mlua::Table, name: &str) -> Result<Option<semver::Version>, Error> {
    let Some(text) = table.get::<Option<String>>(field::VERSION)? else {
        return Ok(None);
    };
    match semver::Version::parse(&text) {
        Ok(version) if version.build.is_empty() && version.pre.is_empty() => Ok(Some(version)),
        _ => Err(ErrorKind::ConfigVersion {
            name: name.to_string(),
            version: text,
        }
        .into()),
    }
}

/// The `version` a user's run file names. A version that will not read
/// fails as the schema names it, when the schema does. A file from a newer
/// dawesome fails before any field is checked: its fields may mean what this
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
        // an error a Rust callback raised, as a theme's bad color, is its own
        .map_err(|source| match super::error::external(&source) {
            Some(inner) => inner.clone(),
            None => ErrorKind::Run {
                name: name.to_string(),
                source: super::error::trimmed(source),
            }
            .into(),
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
    if let Some(linux) = table.get::<Option<mlua::Table>>(field::LINUX)? {
        super::schema::CONFIG_LINUX.check(&linux, None)?;
        if let Some(realtime) = linux.get::<Option<mlua::Table>>(field::REALTIME)? {
            super::schema::CONFIG_LINUX_REALTIME.check(&realtime, None)?;
        }
    }
    if let Some(log) = table.get::<Option<mlua::Table>>(field::LOG)? {
        super::schema::CONFIG_LOG.check(&log, None)?;
    }
    check_defaults(table)?;
    monitor::check(table)?;
    if let Some(tui) = table.get::<Option<mlua::Table>>(field::TUI)? {
        super::schema::CONFIG_TUI.check(&tui, None)?;
        if let Some(meter) = tui.get::<Option<mlua::Table>>(field::METER)? {
            super::schema::CONFIG_METER.check(&meter, Some(METER))?;
            if let Some(latency) = meter.get::<Option<mlua::Table>>(field::LATENCY)? {
                super::schema::CONFIG_LATENCY.check(&latency, Some(LATENCY))?;
                for stage in STAGES {
                    if let Some(budget) = latency.get::<Option<mlua::Table>>(stage)? {
                        super::schema::CONFIG_BUDGET.check(&budget, Some(&stage_name(stage)))?;
                    }
                }
            }
        }
        if let Some(fps) = tui.get::<Option<mlua::Table>>(field::FPS)? {
            super::schema::CONFIG_FPS.check(&fps, Some(FPS))?;
            for level in [field::GOOD, field::OK] {
                if let Some(table) = fps.get::<Option<mlua::Table>>(level)? {
                    let name = format!("{FPS} {level}");
                    super::schema::CONFIG_FPS_LEVEL.check(&table, Some(&name))?;
                }
            }
        }
        if let Some(source) = tui.get::<Option<mlua::Table>>(field::SOURCE)? {
            super::schema::CONFIG_SOURCE.check(&source, None)?;
        }
        if let Some(spectrum) = tui.get::<Option<mlua::Table>>(field::SPECTRUM)? {
            super::schema::CONFIG_TUI_SPECTRUM.check(&spectrum, None)?;
        }
        if let Some(log) = tui.get::<Option<mlua::Table>>(field::LOG)? {
            super::schema::CONFIG_TUI_LOG.check(&log, None)?;
        }
        if let Some(notes) = tui.get::<Option<mlua::Table>>(field::NOTES)? {
            super::schema::CONFIG_TUI_NOTES.check(&notes, None)?;
        }
        if let Some(midi) = tui.get::<Option<mlua::Table>>(field::MIDI)? {
            super::schema::CONFIG_TUI_MIDI.check(&midi, None)?;
        }
        monitor::check_show(&tui)?;
        if let Some(footer) = tui.get::<Option<mlua::Table>>(field::FOOTER)? {
            super::schema::CONFIG_FOOTER.check(&footer, None)?;
        }
        if let Some(diagnostics) = tui.get::<Option<mlua::Table>>(field::DIAGNOSTICS)? {
            super::schema::CONFIG_DIAGNOSTICS.check(&diagnostics, None)?;
        }
        color::check(&tui)?;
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
/// field by field; a list of values, such as `{ width, height }`, is
/// replaced whole.
fn overlay(base: &mlua::Table, over: &mlua::Table) -> mlua::Result<()> {
    for pair in over.pairs::<mlua::Value, mlua::Value>() {
        let (key, value) = pair?;
        match (base.get::<mlua::Value>(key.clone())?, value) {
            (mlua::Value::Table(inner), mlua::Value::Table(value))
                if write::nested(&inner) && write::holds_options(&inner)? =>
            {
                overlay(&inner, &value)?;
            }
            (_, value) => base.set(key, value)?,
        }
    }
    Ok(())
}

/// `low` and `high` from `table`, once `low` is known to be below `high`.
/// `what` names the table in the error.
pub(super) fn ordered(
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
const METER: &str = "settings.lua tui meter";
const LATENCY: &str = "settings.lua tui meter latency";
const FPS: &str = "settings.lua tui fps";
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

/// Each frame rate level's floor, `ok` below `good`.
fn fps_floors(fps: &mlua::Table) -> Result<Fps, Error> {
    let floor =
        |level: &str| -> mlua::Result<f64> { fps.get::<mlua::Table>(level)?.get(field::FLOOR) };
    let (ok, good) = (floor(field::OK)?, floor(field::GOOD)?);
    if ok >= good {
        let order = ErrorKind::ConfigOrder {
            low: field::OK,
            low_value: ok,
            high: field::GOOD,
            high_value: good,
        };
        return Err(Error::named(order, FPS, None));
    }
    Ok(Fps {
        good: good as f32,
        ok: ok as f32,
    })
}

/// The severity whose `daw.log.level` constant is `value`.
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

/// `config` without the `version` its file names, which says only when the
/// file was written: a rewrite moves it on and loads the same.
fn unversioned(config: &Config) -> Config {
    let mut config = config.clone();
    config.settings.retain(|(path, _)| path != field::VERSION);
    config
}

/// The settings from a checked, complete table.
fn settings(lua: &mlua::Lua, table: &mlua::Table) -> Result<Config, Error> {
    let tui: mlua::Table = table.get(field::TUI)?;
    let ms = |key: &str| -> mlua::Result<Duration> {
        Ok(Duration::from_secs_f64(tui.get::<f64>(key)? / 1000.0))
    };
    let meter: mlua::Table = tui.get(field::METER)?;
    let latency: mlua::Table = meter.get(field::LATENCY)?;
    let (floor, ceil) = ordered(&latency, LATENCY, field::FLOOR, field::CEIL)?;
    let fps: mlua::Table = tui.get(field::FPS)?;
    let log: mlua::Table = table.get(field::LOG)?;
    let input_audio: mlua::Table = table.get::<mlua::Table>(field::INPUT)?.get(field::AUDIO)?;
    let watchdog: mlua::Table = table.get(field::WATCHDOG)?;
    let realtime: mlua::Table = table
        .get::<mlua::Table>(field::LINUX)?
        .get(field::REALTIME)?;
    let buffer: mlua::Table = table.get(field::BUFFER)?;
    let frames: u32 = buffer.get(field::SIZE)?;
    let max: u32 = buffer.get(field::MAX)?;
    if frames > max {
        return Err(ErrorKind::BufferSize {
            size: frames,
            max,
            origin: BufferOrigin::Settings,
        }
        .into());
    }
    let source: mlua::Table = tui.get(field::SOURCE)?;
    let monitors: mlua::Table = table.get(field::MONITOR)?;
    let scope: mlua::Table = monitors.get(field::SCOPE)?;
    let spectrum: mlua::Table = monitors.get(field::SPECTRUM)?;
    let pane: mlua::Table = tui.get(field::LOG)?;
    let footer: mlua::Table = tui.get(field::FOOTER)?;
    let diagnostics: mlua::Table = tui.get(field::DIAGNOSTICS)?;
    let size: usize = spectrum.get(field::SIZE)?;
    if !size.is_power_of_two() {
        return Err(ErrorKind::SpectrumSize { size }.into());
    }
    let within = |table: &mlua::Table, key: &str| -> mlua::Result<Duration> {
        Ok(Duration::from_secs_f64(table.get::<f64>(key)? / 1000.0))
    };
    let fps = fps_floors(&fps)?;
    Ok(Config {
        buffer: BufferConfig {
            // 0 asks for nothing, the same as leaving it out
            size: Some(frames).filter(|&frames| frames > 0),
            fixed: buffer.get(field::FIXED)?,
            max,
            factor: buffer.get(field::FALLBACK_FACTOR)?,
            origin: BufferOrigin::Settings,
        },
        queue: table.get::<mlua::Table>(field::INPUT)?.get(field::QUEUE)?,
        mute_fade: within(&buffer, field::MUTE_FADE)?,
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
        linux: LinuxConfig {
            realtime: RealtimeConfig {
                priority: realtime.get(field::PRIORITY)?,
                cpu_limit: within(&realtime, field::CPU_LIMIT_MS)?,
                recover: within(&realtime, field::RECOVER_MS)?,
                demotions_max: realtime.get(field::DEMOTIONS_MAX)?,
            },
        },
        tui: TuiConfig {
            poll: ms(field::POLL)?,
            meter_fall: Duration::from_secs_f64(meter.get::<f64>(field::FALL)? / 1000.0),
            meter_floor_db: meter.get(field::FLOOR)?,
            latency_window: Duration::from_secs_f64(latency.get::<f64>(field::WINDOW)? / 1000.0),
            latency_records: latency.get(field::RECORDS)?,
            latency_floor_ms: floor as f32,
            latency_ceil_ms: ceil as f32,
            input_budget: budget(&latency, field::INPUT)?,
            midi_budget: budget(&latency, field::MIDI)?,
            render_budget: budget(&latency, field::RENDER)?,
            output_budget: budget(&latency, field::OUTPUT)?,
            total_budget: budget(&latency, field::TOTAL)?,
            fps,
            clip_level: level(lua, &log.get(field::CLIP)?)?,
            faults: tui.get(field::FAULTS)?,
            source_tee: within(&source, field::TEE)?,
            scope_history: within(&scope, field::HISTORY)?,
            scope_cycles: scope.get(field::CYCLES)?,
            spectrum_size: size,
            spectrum_floor_db: spectrum.get(field::FLOOR)?,
            spectrum_height: tui
                .get::<mlua::Table>(field::SPECTRUM)?
                .get(field::HEIGHT)?,
            log_rows: pane.get(field::ROWS)?,
            midi_notes: tui.get::<mlua::Table>(field::MIDI)?.get(field::NOTES)?,
            notes_degrees: tui.get::<mlua::Table>(field::NOTES)?.get(field::DEGREES)?,
            log_queue: pane.get(field::QUEUE)?,
            log_history: pane.get(field::HISTORY)?,
            log_wrap: pane.get(field::WRAP)?,
            monitor_show: monitor::shown(lua, &tui)?,
            monitor_tuner_interval: monitor::tuner_interval(&monitors)?,
            monitor_tuner_range: monitor::tuner_range(&monitors)?,
            monitor_tuner_tolerances: monitor::tolerances(&monitors)?,
            monitor_tuner_scale: monitor::scale(&monitors)?,
            monitor_tuner_pill_inset: monitor::tuner(&monitors, field::PILL_INSET)? as u16,
            monitor_tuner_window: Duration::from_secs_f64(
                f64::from(monitor::tuner(&monitors, field::WINDOW)?) / 1000.0,
            ),
            monitor_tuner_clarity: monitor::tuner(&monitors, field::CLARITY)?,
            monitor_tuner_harmonic: monitor::tuner(&monitors, field::HARMONIC)?,
            monitor_tuner_floor_db: monitor::tuner(&monitors, field::FLOOR)?,
            monitor_peak_warn_db: monitor::peak_warn(&monitors)?,
            footer_fade: within(&footer, field::FADE)?,
            footer_flash: within(&footer, field::FLASH)?,
            footer_blink: within(&footer, field::BLINK)?,
            diagnostics_visible: diagnostics.get(field::VISIBLE)?,
            unmute_auto: tui.get(field::UNMUTE_AUTO)?,
            unmute_warn: tui.get(field::UNMUTE_WARN)?,
            colors: color::colors(lua, &tui)?,
        },
        log: LogConfig {
            level: level(lua, &log.get(field::LEVEL)?)?,
            age_hours: log.get(field::AGE)?,
            size_kb: log.get(field::SIZE)?,
            strict: log.get(field::STRICT)?,
            stream: within(&log, field::STREAM_MS)?,
        },
        defaults: constructor_defaults(table)?,
        bake: bake(table)?,
        settings: {
            let mut settings = Vec::new();
            let literal = write::literal(lua)?;
            write::effective(&literal, &write::options(lua)?, table, "", &mut settings)?;
            settings
        },
    })
}

mod buffer;
mod color;
mod lacking;
mod luarc;
mod monitor;
mod rewrite;
mod source;
#[cfg(test)]
mod tests;
mod write;

pub use buffer::buffer;

pub use lacking::{lacking, lacking_now, Lacking};
pub use luarc::{library_line, luarc, Luarc};
#[cfg(test)]
use rewrite::verified;
pub use rewrite::Refusal;
pub(super) use rewrite::{rewrite, Rewritten};
