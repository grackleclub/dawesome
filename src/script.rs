//! Lua in, `spec` out, and the only place `mlua` appears. Loads a scene,
//! checks it, and bakes it into [`crate::spec`] data; Lua is dropped once
//! the scene is returned.

mod bake;
mod chunks;
mod config;
pub mod devices;
mod error;
mod fault;
mod feed;
mod filter;
mod folders;
pub mod home;
mod keymap;
pub mod log;
mod midi;
mod presets;
mod sandbox;
pub mod scenes;
mod schema;
mod structure;
pub mod sync;

use crate::spec::{Diagnostic, DiagnosticKind, Freqs, Scene};
#[cfg(test)]
pub(crate) use config::defaults as config_defaults;
pub use config::{
    built_in_config, config, custom_folder, folders, lacking as config_lacking,
    lacking_now as config_lacking_now, library_line, log_path, luarc, outdated as config_outdated,
    report_path, settings_path, template as config_template, Lacking, Luarc, SETTINGS,
};
pub use error::{path_text, restore, At, Error, ErrorKind, Frame, PathSegment, SpecProblem, SYNC};
pub use fault::LuaFault;
use feed::Played;
use keymap::keymap;

#[cfg(test)]
pub(crate) mod tests;

const LUA_SLOPE: &str = include_str!("../lua/slope.lua");
const LUA_ENVELOPE: &str = include_str!("../lua/envelope.lua");
const LUA_TUNING: &str = include_str!("../lua/tuning.lua");
const LUA_INSTRUMENT: &str = include_str!("../lua/instrument.lua");
const LUA_SEQUENCE: &str = include_str!("../lua/sequence.lua");
const LUA_INPUT: &str = include_str!("../lua/input.lua");
const LUA_KEYBOARD: &str = include_str!("../lua/input/keyboard.lua");
const LUA_MIDI: &str = include_str!("../lua/input/midi.lua");
const LUA_CONNECT: &str = include_str!("../lua/input/connect.lua");
const LUA_INPUT_AUDIO: &str = include_str!("../lua/input/audio.lua");
const LUA_OUTPUT: &str = include_str!("../lua/output.lua");
const LUA_OUTPUT_AUDIO: &str = include_str!("../lua/output/audio.lua");
const LUA_FILTER: &str = include_str!("../lua/filter.lua");
const LUA_OSC: &str = include_str!("../lua/osc.lua");
const LUA_SCENE: &str = include_str!("../lua/scene.lua");
const LUA_LFO: &str = include_str!("../lua/lfo.lua");
const LUA_ROOT: &str = include_str!("../lua/daw.lua");
const LUA_CONSTRUCT: &str = include_str!("../lua/construct.lua");
const LUA_LOADING: &str = include_str!("../lua/loading.lua");

/// Every embedded module, by the name `require` finds it under.
const MODULES: [(&str, &str); 18] = [
    (module::CONSTRUCT, LUA_CONSTRUCT),
    (module::SLOPE, LUA_SLOPE),
    (module::ENVELOPE, LUA_ENVELOPE),
    (module::TUNING, LUA_TUNING),
    (module::INSTRUMENT, LUA_INSTRUMENT),
    (module::SEQUENCE, LUA_SEQUENCE),
    (module::INPUT, LUA_INPUT),
    (module::CONNECT, LUA_CONNECT),
    (module::KEYBOARD, LUA_KEYBOARD),
    (module::MIDI, LUA_MIDI),
    (module::INPUT_AUDIO, LUA_INPUT_AUDIO),
    (module::OUTPUT, LUA_OUTPUT),
    (module::OUTPUT_AUDIO, LUA_OUTPUT_AUDIO),
    (module::FILTER, LUA_FILTER),
    (module::OSC, LUA_OSC),
    (module::SCENE, LUA_SCENE),
    (module::LFO, LUA_LFO),
    (module::ROOT, LUA_ROOT),
];

/// Installs the one module searcher `require` uses, in place of Lua's own,
/// so nothing resolves from the shell's cwd, the system's Lua folders, or a
/// native library.
///
/// `daw` and `daw.*` are the binary's own. Every other name is looked
/// for in `dir`, then in `home`; with no home folder, among the stock
/// files in the binary. On disk `a.b` is `a/b.lua` or `a/b/init.lua`.
fn lua_register(
    lua: &mlua::Lua,
    dir: Option<std::path::PathBuf>,
    home: Option<std::path::PathBuf>,
) -> Result<(), Error> {
    lua.set_app_data(chunks::Chunks::new(dir.clone(), home.clone()));
    let package: mlua::Table = lua.globals().get(field::PACKAGE)?;
    let folders = folders::table(lua, home.clone())?;

    // a chunk argument, never a global or module, so no scene reaches it
    let fail = lua.create_function(fault::raise)?;
    lua.set_named_registry_value(FAIL, &fail)?;
    let searcher = lua.create_function(move |lua, name: String| -> mlua::Result<mlua::Value> {
        let raise = |lua: &mlua::Lua, kind: ErrorKind| {
            mlua::Error::external(Error::from(kind).made_at(user_site(lua).as_deref()))
        };
        let Some(relative) = module_path(&name) else {
            return Err(raise(lua, ErrorKind::ModuleName { name }));
        };
        if name == module::ROOT || name.starts_with("daw.") {
            return match MODULES.iter().find(|(module, _)| *module == name) {
                Some((module, src)) => Ok(mlua::Value::Function(
                    lua.load(*src)
                        .set_name(*module)
                        .into_function()?
                        .bind(fail.clone())?,
                )),
                None => Err(raise(lua, ErrorKind::NoBuiltIn { name })),
            };
        }
        let mut tried = Vec::new();
        let mut found = match &dir {
            Some(dir) => find(dir, &relative, &mut tried)?,
            None => None,
        };
        if let (None, Some(home)) = (&found, &home) {
            found = find(home, &relative, &mut tried)?;
        }
        if let Some((path, source)) = found {
            return Ok(mlua::Value::Function(wrapped(lua, &name, &path, source)?));
        }
        let file = format!("{}.lua", name.replace('.', "/"));
        let defaulted: Option<String> = lua.named_registry_value(DEFAULT)?;
        if let (Some(_), Some(source), true) = (
            &home,
            home::stock(&file),
            defaulted.as_deref() == Some(&name),
        ) {
            let fell_back: mlua::Table = lua.named_registry_value(FELL_BACK)?;
            fell_back.set(name.as_str(), true)?;
            let path = std::path::PathBuf::from(format!("{STOCK}/{file}"));
            return Ok(mlua::Value::Function(wrapped(
                lua,
                &name,
                &path,
                source.to_string(),
            )?));
        }
        if home.is_some() && home::stock(&file).is_some() {
            let why: Option<String> = lua.named_registry_value(WHY)?;
            let why = why.unwrap_or_else(|| format!("needed by require(\"{name}\")"));
            let missing = Error::from(ErrorKind::StockMissing { file, why });
            return Err(mlua::Error::external(
                missing.made_at(user_site(lua).as_deref()),
            ));
        }
        if home.is_none() {
            if let Some(source) = home::stock(&file) {
                let path = std::path::PathBuf::from(format!("{STOCK}/{file}"));
                return Ok(mlua::Value::Function(wrapped(
                    lua,
                    &name,
                    &path,
                    source.to_string(),
                )?));
            }
            return Err(raise(
                lua,
                ErrorKind::NoModule {
                    name,
                    tried,
                    stock: Some(file),
                },
            ));
        }
        Err(raise(
            lua,
            ErrorKind::NoModule {
                name,
                tried,
                stock: None,
            },
        ))
    })?;
    lua.set_named_registry_value(LOADING, lua.create_table()?)?;
    lua.set_named_registry_value(REQUIRING, lua.create_table()?)?;
    // LuaJIT is Lua 5.1, where the searchers are `package.loaders`
    package.set(field::LOADERS, lua.create_sequence_from([searcher])?)?;
    // unused once the searchers are replaced; cleared so nothing reads them
    package.set(field::PATH, "")?;
    package.set(field::CPATH, "")?;

    // `daw.site` is a Rust function, not Lua: it names the line that
    // called a constructor by reading the call stack directly, so no scene
    // ever needs Lua's debug library, which mlua leaves out anyway
    let loaded: mlua::Table = package.get(field::LOADED)?;
    loaded.set(module::SITE, lua.create_function(|lua, ()| Ok(site(lua)))?)?;
    lua.set_named_registry_value(BUILT_IN_COPIES, lua.create_table()?)?;
    lua.set_named_registry_value(FELL_BACK, lua.create_table()?)?;
    let stock = lua.create_function(|lua, (name, why): (String, String)| {
        let requiring: mlua::Table = lua.named_registry_value(REQUIRING)?;
        if requiring.get::<Option<bool>>(name.as_str())?.is_some() {
            return Ok(mlua::Value::Nil);
        }
        let copies: mlua::Table = lua.named_registry_value(BUILT_IN_COPIES)?;
        if let Some(value) = copies.get::<Option<mlua::Value>>(name.as_str())? {
            return Ok(value);
        }
        lua.set_named_registry_value(WHY, why.as_str())?;
        lua.set_named_registry_value(DEFAULT, name.as_str())?;
        let require: mlua::Function = lua.globals().get(field::REQUIRE)?;
        let required = require.call::<mlua::Value>(name.as_str());
        lua.unset_named_registry_value(WHY)?;
        lua.unset_named_registry_value(DEFAULT)?;
        let fell_back: mlua::Table = lua.named_registry_value(FELL_BACK)?;
        if fell_back.get::<Option<bool>>(name.as_str())?.is_none() {
            return required;
        }
        fell_back.set(name.as_str(), mlua::Value::Nil)?;
        let value = required?;
        // kept apart, so a by-name use of the missing file still fails
        let package: mlua::Table = lua.globals().get(field::PACKAGE)?;
        let loaded: mlua::Table = package.get(field::LOADED)?;
        loaded.set(name.as_str(), mlua::Value::Nil)?;
        copies.set(name.as_str(), value.clone())?;
        let file = format!("{}.lua", name.replace('.', "/"));
        home::events::stock_missing(&file, &why, error::SYNC);
        if let Some(mut fallbacks) = lua.app_data_mut::<Fallbacks>() {
            fallbacks.0.push(file);
        }
        Ok(value)
    })?;
    loaded.set(module::STOCK, stock)?;
    loaded.set(module::FOLDERS, folders)?;
    loaded.set(module::LOG, log::table(lua)?)?;
    Ok(())
}

/// `fail`, kept so a test can look for it where a scene could reach.
const FAIL: &str = "daw.fail";

/// Why a stock file is being required, set by `daw.stock` for the
/// searcher to name when the file is missing.
const WHY: &str = "daw.stock.why";

/// The module `daw.stock` is requiring as a language default, which
/// falls back to the built-in copy when missing from the home folder.
const DEFAULT: &str = "daw.stock.default";

/// The modules the searcher gave a built-in copy for, by name: a set, as
/// one default's file can need another, as envelope/gate.lua needs
/// slope/linear.lua.
const FELL_BACK: &str = "daw.stock.fell_back";

/// The stock files a built-in copy stood in for, in this load.
struct Fallbacks(Vec<String>);

/// Built-in copies used as defaults, by module name.
const BUILT_IN_COPIES: &str = "daw.stock.built_in";

/// `file:line` of the innermost user file on the stack: the line a
/// missing module was needed by.
fn user_site(lua: &mlua::Lua) -> Option<String> {
    (0..64).find_map(|level| {
        lua.inspect_stack(level, |debug| {
            let source = debug.source();
            let id = source.source.as_deref()?.strip_prefix('@')?.to_string();
            let file = chunks::path_of(lua, &id);
            Some(match debug.current_line() {
                Some(line) => format!("{file}:{line}"),
                None => file,
            })
        })
        .flatten()
    })
}

/// Where a stock file read from the binary says it came from.
const STOCK: &str = "(stock)";

/// Module `name`, the file at `path` holding `source`, as a function that
/// runs it in the sandbox with its path on the loading stack.
fn wrapped(
    lua: &mlua::Lua,
    name: &str,
    path: &std::path::Path,
    source: String,
) -> mlua::Result<mlua::Function> {
    let chunk = sandbox::chunk(lua, source, &format!("@{}", chunks::id(lua, path)))?;
    let loading: mlua::Table = lua.named_registry_value(LOADING)?;
    let requiring: mlua::Table = lua.named_registry_value(REQUIRING)?;
    lua.load(LUA_LOADING).set_name(LOADING).call((
        loading,
        chunk.into_function()?,
        path.display().to_string(),
        requiring,
        name,
    ))
}

/// Where a value was made when no Lua line called its constructor.
const BUILT_IN: &str = "built in";

/// The registry stack of files `require` is running, innermost last, and
/// the name of the chunk that keeps it.
const LOADING: &str = "daw.loading";

/// The modules whose files are running now, by name: `daw.stock` gives
/// nil for one, as envelope/gate.lua builds the envelope that is
/// every other envelope's default.
const REQUIRING: &str = "daw.requiring";

/// `file:line` of the code that called a constructor. Level 0 is this
/// function, 1 the constructor, 2 whoever called the constructor.
fn site(lua: &mlua::Lua) -> String {
    // called from Rust, as the default keyboard is
    let at = at(lua, 2).unwrap_or_else(|| BUILT_IN.to_string());
    // a module ending in `return daw.instrument({…})` tail-calls it, which
    // leaves the wrapper that runs the module as the caller
    if at.starts_with(&format!("{LOADING}:")) {
        let loading: mlua::Table = match lua.named_registry_value(LOADING) {
            Ok(loading) => loading,
            Err(_) => return at,
        };
        if let Ok(Some(path)) = loading.raw_get::<Option<String>>(loading.raw_len()) {
            return path;
        }
    }
    at
}

/// `file:line` of the function `level` calls up the stack, or `None` when
/// the stack is not that deep.
fn at(lua: &mlua::Lua, level: usize) -> Option<String> {
    lua.inspect_stack(level, |debug| {
        let source = debug.source();
        let file = chunk(lua, source.source.as_deref(), source.short_src.as_deref());
        match debug.current_line() {
            Some(line) => format!("{file}:{line}"),
            None => file,
        }
    })
}

/// The file a chunk came from, as `at` names it.
fn chunk(lua: &mlua::Lua, source: Option<&str>, short_src: Option<&str>) -> String {
    // `short_src` cuts a long path short; `source` keeps all of it
    match source.and_then(|s| s.strip_prefix('@')) {
        Some(id) => chunks::path_of(lua, id),
        None => {
            let short = short_src.unwrap_or_default();
            // embedded modules show as [string "daw.instrument"]
            short
                .strip_prefix("[string \"")
                .and_then(|rest| rest.strip_suffix("\"]"))
                .unwrap_or(short)
                .to_string()
        }
    }
}

// Every name crossing the Lua/Rust boundary, in one place.

/// Names the embedded modules are registered under. Used both to register
/// them and to require them, so the two cannot drift.
mod module {
    /// The helper every constructor builds its value with; not re-exported.
    pub(super) const CONSTRUCT: &str = "daw.construct";
    pub(super) const SLOPE: &str = "daw.slope";
    pub(super) const ENVELOPE: &str = "daw.envelope";
    pub(super) const TUNING: &str = "daw.tuning";
    pub(super) const INSTRUMENT: &str = "daw.instrument";
    pub(super) const SEQUENCE: &str = "daw.sequence";
    pub(super) const INPUT: &str = "daw.input";
    /// `:connect`, shared by every input; not re-exported.
    pub(super) const CONNECT: &str = "daw.input.connect";
    pub(super) const KEYBOARD: &str = "daw.input.keyboard";
    pub(super) const MIDI: &str = "daw.input.midi";
    pub(super) const INPUT_AUDIO: &str = "daw.input.audio";
    pub(super) const OUTPUT: &str = "daw.output";
    pub(super) const OUTPUT_AUDIO: &str = "daw.output.audio";
    pub(super) const FILTER: &str = "daw.filter";
    pub(super) const OSC: &str = "daw.osc";
    pub(super) const SCENE: &str = "daw.scene";
    pub(super) const LFO: &str = "daw.lfo";
    /// Re-exports every other module; the sandbox sets it as `daw`.
    pub(super) const ROOT: &str = "daw";
    /// a Rust function, set straight into `package.loaded`
    pub(super) const SITE: &str = "daw.site";
    /// a Rust function, set straight into `package.loaded`: requires a
    /// stock module as a default, or its built-in copy when missing; nil
    /// while that module's own file runs
    pub(super) const STOCK: &str = "daw.stock";
    /// a Rust table, set straight into `package.loaded`: each folder of
    /// `DAWESOME_HOME` by the name it shares, as `wave` for `wave/`
    pub(super) const FOLDERS: &str = "daw.folders";
    /// a Rust table, set straight into `package.loaded`
    pub(super) const LOG: &str = "daw.log";
    /// a Rust table, set straight into `package.loaded`: the `*_default`
    /// settings by field name, read by each constructor when called
    pub(super) const DEFAULTS: &str = "daw.defaults";
}

mod field {
    pub(super) const REQUIRE: &str = "require";

    pub(super) const OSCILLATOR: &str = "oscillator";
    pub(super) const WAVEFORMS: &str = "waveforms";
    pub(super) const SLOPES: &str = "slopes";
    pub(super) const POSITION: &str = "position";
    pub(super) const POSITION_MOD: &str = "position_mod";
    pub(super) const WAVE: &str = "wave";
    pub(super) const RATE: &str = "rate";
    pub(super) const DEPTH: &str = "depth";
    pub(super) const DEPTH_HZ: &str = "depth_hz";
    pub(super) const DEPTH_OCTAVES: &str = "depth_octaves";
    pub(super) const ENVELOPE: &str = "envelope";
    pub(super) const VOICE_COUNT: &str = "voice_count";

    pub(super) const ATTACK: &str = "attack";
    pub(super) const ATTACK_CURVE: &str = "attack_curve";
    pub(super) const DECAY: &str = "decay";
    pub(super) const DECAY_CURVE: &str = "decay_curve";
    pub(super) const SUSTAIN: &str = "sustain";
    pub(super) const RELEASE: &str = "release";
    pub(super) const RELEASE_CURVE: &str = "release_curve";

    pub(super) const BPM: &str = "bpm";
    pub(super) const PLAY: &str = "play";
    pub(super) const DIVISION: &str = "division";
    pub(super) const STEPS: &str = "steps";
    pub(super) const CHAIN: &str = "chain";
    pub(super) const LOOP: &str = "loop";

    pub(super) const NAME: &str = "name";
    pub(super) const NOTE: &str = "note";
    pub(super) const INSTRUMENT: &str = "instrument";
    pub(super) const DURATION: &str = "duration";
    pub(super) const VELOCITY: &str = "velocity";

    pub(super) const LAYOUT: &str = "layout";
    pub(super) const GATE: &str = "gate";
    pub(super) const AUTOREPEAT_THRESHOLD: &str = "autorepeat_threshold";
    pub(super) const DOUBLETAP_THRESHOLD: &str = "doubletap_threshold";
    pub(super) const OCTAVE: &str = "octave";
    pub(super) const OCTAVE_LOW: &str = "octave_low";
    pub(super) const OCTAVE_HIGH: &str = "octave_high";

    pub(super) const DEVICE: &str = "device";
    pub(super) const AUTO: &str = "auto";

    pub(super) const TUNING: &str = "tuning";

    pub(super) const FILTER: &str = "filter";
    // reserved: stamped by the daw.filter constructors, never by users
    pub(super) const KIND: &str = "_kind";

    // what constructors stamp on the metatable of the table they return
    pub(super) const STAMP_KIND: &str = "kind";
    pub(super) const STAMP_AT: &str = "at";
    /// the instruments `input:connect` routed an input to
    pub(super) const STAMP_CONNECTED: &str = "connected";
    /// the options a keyboard's scene set, rather than left to defaults
    pub(super) const STAMP_SET: &str = "set";
    pub(super) const CUTOFF: &str = "cutoff";
    pub(super) const CUTOFF_MOD: &str = "cutoff_mod";
    pub(super) const RESONANCE: &str = "resonance";
    pub(super) const GAIN: &str = "gain";

    // Lua's own, not ours: these can never be renamed, but a typo breaks
    // identically, and `PATH` is also written to
    pub(super) const CALL: &str = "__call";
    pub(super) const INDEX: &str = "__index";
    pub(super) const PACKAGE: &str = "package";

    pub(super) const VERSION: &str = "version";
    pub(super) const BUFFER: &str = "buffer";
    pub(super) const FIXED: &str = "fixed";
    pub(super) const MAX: &str = "max";
    pub(super) const FALLBACK_FACTOR: &str = "fallback_factor";
    pub(super) const QUEUE: &str = "queue";
    pub(super) const COUNT_WARN: &str = "count_warn";
    pub(super) const EDITOR: &str = "editor";
    pub(super) const INDEX_POLL: &str = "index_poll";
    pub(super) const AUDIO: &str = "audio";
    pub(super) const TUI: &str = "tui";
    pub(super) const LOG: &str = "log";
    pub(super) const LEVEL: &str = "level";
    pub(super) const AGE: &str = "age";
    pub(super) const STRICT: &str = "strict";
    pub(super) const POLL: &str = "poll";
    pub(super) const METER_HOLD: &str = "meter_hold";
    pub(super) const METER_FALL: &str = "meter_fall";
    pub(super) const METER_FLOOR: &str = "meter_floor";
    pub(super) const METER_LATENCY: &str = "meter_latency";
    pub(super) const METER_FPS: &str = "meter_fps";
    pub(super) const FAULTS: &str = "faults";
    pub(super) const SOURCE: &str = "source";
    pub(super) const STREAM: &str = "stream";
    pub(super) const CHANNEL: &str = "channel";
    pub(super) const TEE: &str = "tee";
    pub(super) const SCOPE: &str = "scope";
    pub(super) const HISTORY: &str = "history";
    pub(super) const CYCLES: &str = "cycles";
    pub(super) const SPECTRUM: &str = "spectrum";
    pub(super) const SIZE: &str = "size";
    pub(super) const HEIGHT: &str = "height";
    pub(super) const ROWS: &str = "rows";
    pub(super) const WINDOW: &str = "window";
    pub(super) const RECORDS: &str = "records";
    pub(super) const FLOOR: &str = "floor";
    pub(super) const CEIL: &str = "ceil";
    pub(super) const INPUT: &str = "input";
    pub(super) const MIDI: &str = "midi";
    pub(super) const RENDER: &str = "render";
    pub(super) const OUTPUT: &str = "output";
    pub(super) const TOTAL: &str = "total";
    pub(super) const WARN: &str = "warn";
    pub(super) const DANGER: &str = "danger";
    pub(super) const LOADERS: &str = "loaders";
    pub(super) const CPATH: &str = "cpath";
    pub(super) const LOADED: &str = "loaded";
    pub(super) const PATH: &str = "path";
    pub(super) const WATCHDOG: &str = "watchdog";
    pub(super) const THRESHOLD_MS: &str = "threshold_ms";
    pub(super) const THRESHOLD_BUFFERS: &str = "threshold_buffers";
    pub(super) const RETRY_MS: &str = "retry_ms";
    pub(super) const BPM_DEFAULT: &str = "bpm_default";
    pub(super) const VOICE_COUNT_DEFAULT: &str = "voice_count_default";
    pub(super) const DURATION_DEFAULT: &str = "duration_default";
    pub(super) const VELOCITY_DEFAULT: &str = "velocity_default";
    pub(super) const DIVISION_DEFAULT: &str = "division_default";
    pub(super) const LOOP_DEFAULT: &str = "loop_default";
    pub(super) const RATE_DEFAULT: &str = "rate_default";
    pub(super) const DEPTH_DEFAULT: &str = "depth_default";
    pub(super) const RESONANCE_DEFAULT: &str = "resonance_default";
    pub(super) const GAIN_DEFAULT: &str = "gain_default";
    pub(super) const KEYBOARD: &str = "keyboard";
    pub(super) const WAVE_GROUP: &str = "wave";
    pub(super) const SLOPE: &str = "slope";
    pub(super) const TABLE_SIZE: &str = "table_size";
    pub(super) const POINTS: &str = "points";
    pub(super) const STEAL_GLIDE: &str = "steal_glide";
    pub(super) const CUTOFF_GLIDE: &str = "cutoff_glide";
    pub(super) const GATE_DEFAULT: &str = "gate_default";
    pub(super) const AUTOREPEAT_THRESHOLD_DEFAULT: &str = "autorepeat_threshold_default";
    pub(super) const DOUBLETAP_THRESHOLD_DEFAULT: &str = "doubletap_threshold_default";
    pub(super) const OCTAVE_DEFAULT: &str = "octave_default";
    pub(super) const OCTAVE_LOW_DEFAULT: &str = "octave_low_default";
    pub(super) const OCTAVE_HIGH_DEFAULT: &str = "octave_high_default";
    pub(super) const SCENE: &str = "scene";
    pub(super) const SEQUENCE: &str = "sequence";
    pub(super) const LFO: &str = "lfo";
    pub(super) const OSC: &str = "osc";
}

/// The scene at `path`, or `scene/default.lua` without one (the stock
/// one without a home folder), as [`load`] gives it, with every file in
/// `custom`'s `instrument/` baked after the scene's own, so a picker can
/// offer each. A file that does not bake is a warning, and left out.
pub(crate) fn live(
    path: Option<&std::path::Path>,
    sample_rate: u32,
    custom: Option<&std::path::Path>,
    config: &crate::spec::Config,
) -> Result<Scene, Error> {
    let (source, name, dir) = match (path, custom) {
        (Some(path), _) => (read(path)?, path.display().to_string(), path.parent()),
        (None, Some(home)) => {
            let path = home.join(scenes::DEFAULT);
            (read(&path)?, path.display().to_string(), Some(home))
        }
        (None, None) => (
            home::stock(scenes::DEFAULT).unwrap_or_default().to_string(),
            format!("{STOCK}/{}", scenes::DEFAULT),
            None,
        ),
    };
    load_as(&source, &name, sample_rate, dir, custom, config, As::Live)
}

/// The scene at `path`. `require` looks beside it, then in `custom`, the
/// home folder. Constructors fill in `config.defaults`, and a scene playing
/// more than `config.instruments_warn` instruments gets a warning.
pub fn load(
    path: &std::path::Path,
    sample_rate: u32,
    custom: Option<&std::path::Path>,
    config: &crate::spec::Config,
) -> Result<Scene, Error> {
    load_in(
        &read(path)?,
        &path.display().to_string(),
        sample_rate,
        path.parent(),
        custom,
        config,
    )
}

/// The preset at `path` in `folder`, as `instrument`, baked in a scene
/// as that folder's presets are used. `custom` and `config` are as for
/// [`load`].
pub fn load_preset(
    path: &std::path::Path,
    folder: &'static str,
    sample_rate: u32,
    custom: Option<&std::path::Path>,
    config: &crate::spec::Config,
) -> Result<Scene, Error> {
    load_as(
        &read(path)?,
        &path.display().to_string(),
        sample_rate,
        // the folder holding the preset folders, as a scene's own is
        path.parent().and_then(std::path::Path::parent),
        custom,
        config,
        As::Preset(folder),
    )
}

fn read(path: &std::path::Path) -> Result<String, Error> {
    std::fs::read_to_string(path).map_err(|source| match source.kind() {
        std::io::ErrorKind::NotFound => ErrorKind::NoHomeFile {
            name: path.display().to_string(),
            looked: vec![path.to_path_buf()],
            have: None,
            error: Some(source.to_string()),
        }
        .into(),
        _ => Error::io("reading", path, source),
    })
}

/// Same as [`load`] but from a string, so sequences can be tested without
/// fixture files on disk.
#[cfg(test)]
pub(crate) fn load_source(source: &str, name: &str, sample_rate: u32) -> Result<Scene, Error> {
    load_in(source, name, sample_rate, None, None, &config_defaults())
}

/// The source of `relative` under `root`, as a `.lua` file or an
/// `init.lua` in its folder. Paths not found are added to `tried`.
fn find(
    root: &std::path::Path,
    relative: &std::path::Path,
    tried: &mut Vec<std::path::PathBuf>,
) -> mlua::Result<Option<(std::path::PathBuf, String)>> {
    let file = root.join(relative).with_extension("lua");
    let init = root.join(relative).join("init.lua");
    for path in [file, init] {
        match std::fs::read_to_string(&path) {
            Ok(source) => return Ok(Some((path, source))),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => tried.push(path),
            Err(error) => {
                return Err(mlua::Error::external(Error::from(ErrorKind::Io {
                    action: "reading",
                    path,
                    source: std::sync::Arc::new(error),
                })))
            }
        }
    }
    Ok(None)
}

/// `a.b` as the relative path `a/b`, or `None` when a part is empty or
/// holds anything but letters, digits, `_` and `-`, so a name cannot reach
/// outside the folder it is looked for in.
fn module_path(name: &str) -> Option<std::path::PathBuf> {
    let valid = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
    };
    name.split('.')
        .all(valid)
        .then(|| name.split('.').collect())
}

fn load_in(
    source: &str,
    name: &str,
    sample_rate: u32,
    dir: Option<&std::path::Path>,
    custom: Option<&std::path::Path>,
    config: &crate::spec::Config,
) -> Result<Scene, Error> {
    load_as(source, name, sample_rate, dir, custom, config, As::Scene)
}

/// What [`load_as`] loads its source as.
#[derive(Clone, Copy)]
enum As {
    /// A scene, as [`load`] gives it.
    Scene,
    /// A scene that also bakes every instrument in the home folder, for
    /// the picker, as [`live`] gives it.
    Live,
    /// A preset of this folder, as [`load_preset`] gives it.
    Preset(&'static str),
}

/// As [`load_in`], as `what` says.
fn load_as(
    source: &str,
    name: &str,
    sample_rate: u32,
    dir: Option<&std::path::Path>,
    custom: Option<&std::path::Path>,
    config: &crate::spec::Config,
    what: As,
) -> Result<Scene, Error> {
    let lua = mlua::Lua::new();
    lua.set_app_data(Fallbacks(Vec::new()));
    // a scene in the home folder requires from the home folder alone
    let dir = dir.filter(|dir| custom.is_none_or(|home| !dir.starts_with(home)));
    lua_register(
        &lua,
        dir.map(std::path::Path::to_path_buf),
        custom.map(std::path::Path::to_path_buf),
    )?;
    set_defaults(&lua, &config.defaults)?;
    let built = match what {
        As::Scene => scene(&lua, source, name, sample_rate, custom, config, false),
        As::Live => scene(&lua, source, name, sample_rate, custom, config, true),
        As::Preset(folder) => {
            presets::scene(&lua, source, name, folder, sample_rate, custom, config)
        }
    };
    let mut scene = built.map_err(|error| {
        let error = match lua.app_data_ref::<chunks::Chunks>() {
            Some(chunks) => error.resolved(|id| chunks.path(id)),
            None => error,
        };
        let fell_back = lua
            .remove_app_data::<Fallbacks>()
            .map(|fallbacks| fallbacks.0)
            .unwrap_or_default();
        error.after(log::logged(&lua), fell_back)
    })?;
    scene.fallbacks = lua
        .remove_app_data::<Fallbacks>()
        .map(|fallbacks| fallbacks.0)
        .unwrap_or_default();
    Ok(scene)
}

/// Sets `daw.defaults`, which every constructor reads when called.
fn set_defaults(lua: &mlua::Lua, defaults: &crate::spec::DefaultsConfig) -> mlua::Result<()> {
    let package: mlua::Table = lua.globals().get(field::PACKAGE)?;
    let loaded: mlua::Table = package.get(field::LOADED)?;
    loaded.set(module::DEFAULTS, defaults_table(lua, defaults)?)
}

/// The defaults by subject and field name, as `scene.bpm`.
fn defaults_table(
    lua: &mlua::Lua,
    defaults: &crate::spec::DefaultsConfig,
) -> mlua::Result<mlua::Table> {
    let group = |pairs: &[(&str, mlua::Value)]| -> mlua::Result<mlua::Table> {
        let table = lua.create_table()?;
        for (key, value) in pairs {
            table.set(*key, value.clone())?;
        }
        Ok(table)
    };
    let number = mlua::Value::Number;
    let integer = |n: u32| mlua::Value::Integer(n.into());
    let position_mod = group(&[(field::DEPTH, number(defaults.position_mod_depth))])?;
    let keyboard = defaults.keyboard;
    group(&[
        (
            field::SCENE,
            mlua::Value::Table(group(&[(field::BPM, number(defaults.bpm))])?),
        ),
        (
            field::INSTRUMENT,
            mlua::Value::Table(group(&[(
                field::VOICE_COUNT,
                integer(defaults.voice_count),
            )])?),
        ),
        (
            field::NOTE,
            mlua::Value::Table(group(&[
                (field::DURATION, number(defaults.note_duration)),
                (field::VELOCITY, integer(defaults.note_velocity.into())),
            ])?),
        ),
        (
            field::SEQUENCE,
            mlua::Value::Table(group(&[
                (field::DIVISION, number(defaults.sequence_division)),
                (field::LOOP, integer(defaults.sequence_loop)),
            ])?),
        ),
        (
            field::LFO,
            mlua::Value::Table(group(&[(field::RATE, number(defaults.lfo_rate))])?),
        ),
        (
            field::OSC,
            mlua::Value::Table(group(&[(
                field::POSITION_MOD,
                mlua::Value::Table(position_mod),
            )])?),
        ),
        (
            field::FILTER,
            mlua::Value::Table(group(&[
                (field::RESONANCE, number(defaults.filter_resonance)),
                (field::GAIN, number(defaults.filter_gain)),
            ])?),
        ),
        (
            field::KEYBOARD,
            mlua::Value::Table(group(&[
                (field::VELOCITY, integer(keyboard.velocity.into())),
                (field::GATE, number(keyboard.gate)),
                (
                    field::AUTOREPEAT_THRESHOLD,
                    number(keyboard.autorepeat_threshold),
                ),
                (
                    field::DOUBLETAP_THRESHOLD,
                    number(keyboard.doubletap_threshold),
                ),
                (field::OCTAVE, mlua::Value::Integer(keyboard.octave.into())),
                (field::OCTAVE_LOW, integer(keyboard.octave_low)),
                (field::OCTAVE_HIGH, integer(keyboard.octave_high)),
            ])?),
        ),
    ])
}

fn scene(
    lua: &mlua::Lua,
    source: &str,
    name: &str,
    sample_rate: u32,
    custom: Option<&std::path::Path>,
    config: &crate::spec::Config,
    picker: bool,
) -> Result<Scene, Error> {
    // eval to a Value first: a syntax error and a wrong return type both fail
    // this call, and they deserve different messages
    // `@` makes Lua show the name as a file: `e.lua:2:`, not
    // `[string "e.lua"]:2:`
    let id = chunks::id(lua, std::path::Path::new(name));
    let returned: mlua::Value = sandbox::chunk(lua, source, &format!("@{id}"))?
        .eval()
        .map_err(Error::from)?;
    baked(lua, returned, name, sample_rate, custom, config, picker)
}

/// The scene `returned` by the file `name`, checked and baked.
fn baked(
    lua: &mlua::Lua,
    returned: mlua::Value,
    name: &str,
    sample_rate: u32,
    custom: Option<&std::path::Path>,
    config: &crate::spec::Config,
    picker: bool,
) -> Result<Scene, Error> {
    let table = match returned {
        mlua::Value::Table(table) => table,
        other => {
            return Err(Error::from(ErrorKind::ReturnNotATable {
                got: other.type_name(),
            })
            .within(PathSegment::Field("file".to_string())))
        }
    };

    // checked before anything is read, so a wrong value is named by its place
    // in the scene and the line that built it, not by the field that tripped
    let structure = structure::walk(&table, name)?;
    schema::SCENE.check(&table, None)?;

    let require: mlua::Function = lua.globals().get(field::REQUIRE)?;

    let to_hz: mlua::Function = table.get(field::TUNING)?;

    let (freqs, tuning_diagnostics) = tune(&to_hz, sample_rate)?;

    let inputs: Vec<mlua::Table> = table.get::<Option<_>>(field::INPUT)?.unwrap_or_default();
    // each input's kind is checked by the structure walk
    let (keyboards, midis): (Vec<_>, Vec<_>) = inputs
        .into_iter()
        .partition(|input| matches!(structure::kind(input), Ok(Some(kind)) if kind == "keyboard"));
    if keyboards.len() > 1 {
        return Err(ErrorKind::Keyboards {
            count: keyboards.len(),
        }
        .into());
    }
    let keyboard = keyboards.into_iter().next();
    let mut midi = midis
        .iter()
        .map(|input| midi::input(lua, input))
        .collect::<Result<Vec<_>, _>>()?;
    let mut warnings = Vec::new();
    let mut keymap = match &keyboard {
        Some(keyboard) => keymap(lua, keyboard, &mut warnings)?,
        // the keyboard's control keys stay bound with no keyboard to play,
        // or a scene without one could not be stopped or quit
        None => {
            let keyboard: mlua::Table = require.call(module::KEYBOARD)?;
            // a callable table: __call receives the module itself first
            let call: mlua::Function = keyboard
                .metatable()
                .ok_or(ErrorKind::NotCallable {
                    what: module::KEYBOARD,
                })?
                .get(field::CALL)?;
            let stock: mlua::Function = require.call(module::STOCK)?;
            let layout: mlua::Value = stock.call((
                "keyboard.qwerty",
                "the control keys of a scene with no keyboard",
            ))?;
            let opts = lua.create_table()?;
            opts.set(field::LAYOUT, layout)?;
            let mut keymap = keymap(lua, &call.call((keyboard, opts))?, &mut warnings)?;
            keymap.notes.clear();
            keymap
        }
    };

    let filter: Option<filter::FilterSpec> = table.get(field::FILTER)?;

    // checked positive by schema::SCENE
    let bpm: f64 = table.get(field::BPM)?;
    let play: Vec<mlua::Table> = table.get::<Option<_>>(field::PLAY)?.unwrap_or_default();
    let mut played = Played::new(custom, config.bake);
    for sequence in &play {
        played.sequence(lua, sequence, bpm, sample_rate)?;
    }
    let mut diagnostics = warnings;
    // bakes what `input` is connected to, once each, and warns when that
    // is nothing
    let mut connect =
        |input: &mlua::Table, unconnected: DiagnosticKind| -> Result<Vec<usize>, Error> {
            let targets = structure::connected(input)?;
            if targets.is_empty() {
                let mut warning = Diagnostic::new(unconnected);
                warning.at = structure::made_at(input)?;
                diagnostics.push(warning);
            }
            let mut instruments = Vec::new();
            for target in targets {
                let index = played.instrument(lua, target, sample_rate)?;
                if !instruments.contains(&index) {
                    instruments.push(index);
                }
            }
            Ok(instruments)
        };
    if let Some(keyboard) = &keyboard {
        keymap.instruments = connect(keyboard, DiagnosticKind::KeyboardUnconnected)?;
    }
    for (input, table) in midi.iter_mut().zip(&midis) {
        input.instruments = connect(table, DiagnosticKind::MidiUnconnected)?;
    }
    let total_samples = played.total_samples(sample_rate);
    diagnostics.extend(played.diagnostics(config.instruments_warn));
    if picker {
        for name in home::names(custom, "instrument") {
            if let Err(error) = candidate(lua, &mut played, &name, sample_rate) {
                diagnostics.push(Diagnostic::new(DiagnosticKind::LeftOut {
                    name,
                    error: error.to_string(),
                }));
            }
        }
    }
    let reports = played.reports();

    let (filter, filter_report) = filter
        .map(|spec| spec.bake(sample_rate, &config.bake))
        .transpose()?
        .unzip();
    let mut scene = Scene {
        timeline: crate::spec::Timeline {
            instruments: played.instruments,
            events: played.events,
            total_samples,
        },
        freqs,
        keymap,
        midi,
        bpm: bpm as f32,
        sequences: played.sequences,
        reports,
        filter,
        filter_report,
        tuning_diagnostics,
        logged: log::logged(lua),
        diagnostics,
        fallbacks: Vec::new(),
        structure,
    };
    if let Some(report) = &mut scene.filter_report {
        let at = scene
            .structure
            .iter()
            .find(|node| node.path == field::FILTER)
            .map(|node| node.at.clone());
        feed::locate(&mut report.diagnostics, at);
    }
    Ok(scene)
}

/// Bakes `instrument/{name}.lua` into `played`, once however many times
/// the scene reached it.
fn candidate(
    lua: &mlua::Lua,
    played: &mut Played,
    name: &str,
    sample_rate: u32,
) -> Result<usize, Error> {
    let require: mlua::Function = lua.globals().get(field::REQUIRE)?;
    let folders: mlua::Table = require.call(module::FOLDERS)?;
    let files: mlua::Table = folders.get("instrument")?;
    let table = match files.get::<mlua::Value>(name)? {
        mlua::Value::Table(table) => table,
        other => {
            return Err(ErrorKind::NotATable {
                expected: field::INSTRUMENT,
                got: other.type_name(),
            }
            .into())
        }
    };
    match structure::kind(&table)? {
        Some(kind) if kind == field::INSTRUMENT => {}
        Some(got) => {
            let at = structure::made_at(&table)?.unwrap_or_default();
            return Err(ErrorKind::WrongKind {
                expected: field::INSTRUMENT,
                got,
                at,
            }
            .into());
        }
        None => {
            return Err(ErrorKind::PlainTable {
                expected: field::INSTRUMENT,
            }
            .into())
        }
    }
    played.instrument(lua, table, sample_rate)
}

/// Hz for every MIDI note from the scene's tuning.
///
/// A frequency that is not positive and finite stops the load: it would
/// reach the oscillator as a NaN or a frozen phase. One above Nyquist is
/// only a warning, since it plays, folded back to a lower pitch.
fn tune(to_hz: &mlua::Function, sample_rate: u32) -> Result<(Freqs, Vec<Diagnostic>), Error> {
    let notes = (0..128u8).map(f64::from);
    // the check passes only values the f32 table holds, so none clamp
    let (sampled, _) = bake::sample(notes, 0.0..=f64::from(f32::MAX), |x| {
        // an integer, not 69.0, so `math.type` and `tostring` see a note
        let note = x as u8;
        let hz: f64 = to_hz.call(note).map_err(|source| ErrorKind::TuningCall {
            note,
            source: error::trimmed(source),
        })?;
        // checked after narrowing, so a value too large for f32 is caught
        let narrowed = hz as f32;
        if !(narrowed.is_finite() && narrowed > 0.0) {
            return Err(ErrorKind::TuningHz { note, hz }.into());
        }
        Ok(hz)
    })?;
    let mut freqs = [0.0; 128];
    for (slot, hz) in freqs.iter_mut().zip(sampled) {
        *slot = hz;
    }

    let nyquist = sample_rate as f32 / 2.0;
    let mut diagnostics = Vec::new();
    // tunings rise with the note, but nothing requires it, so every note is
    // checked rather than the first one over
    let over: Vec<u8> = (0..128u8)
        .filter(|&note| freqs[note as usize] > nyquist)
        .collect();
    if let (Some(first), Some(last)) = (over.first(), over.last()) {
        diagnostics.push(Diagnostic::new(DiagnosticKind::AboveNyquist {
            first: *first,
            last: *last,
            count: over.len(),
            nyquist,
            sample_rate,
        }));
    }
    Ok((Freqs::new(freqs)?, diagnostics))
}
