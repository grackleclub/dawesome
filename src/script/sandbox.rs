//! The environment user Lua runs in: config, scenes, and the modules they
//! load from disk. A strict allowlist, so anything not named here is gone,
//! and strict globals, so a misspelled name fails where it is written.
//! The embedded modules run in the state's full globals instead.

use mlua::chunk::{AsChunk, Chunk, ChunkMode};
use mlua::{Lua, Table, Value};

/// Base functions kept as they are.
const BASE: [&str; 19] = [
    "pairs",
    "ipairs",
    "type",
    "tostring",
    "tonumber",
    "select",
    "error",
    "assert",
    "pcall",
    "xpcall",
    "setmetatable",
    "getmetatable",
    "rawget",
    "rawset",
    "rawequal",
    "rawlen",
    "next",
    "unpack",
    // resolves only through the searcher `lua_register` installs
    "require",
];

/// Libraries kept as they are, shared with the embedded modules.
const LIBRARIES: [&str; 5] = ["string", "table", "math", "bit", "coroutine"];

/// Where the environment is kept, so every chunk in a state shares one.
const REGISTRY: &str = "synth.sandbox";

/// The sandbox environment for `lua`, made on first use.
pub(super) fn environment(lua: &Lua) -> mlua::Result<Table> {
    if let Some(env) = lua.named_registry_value::<Option<Table>>(REGISTRY)? {
        return Ok(env);
    }
    let globals = lua.globals();
    let env = lua.create_table()?;
    for name in BASE.iter().chain(&LIBRARIES) {
        // rawlen, bit and the like exist only on some Lua versions
        env.set(*name, globals.get::<Value>(*name)?)?;
    }
    // every string reaches this table through its metatable, so `dump`
    // goes from the library itself
    let string: Table = globals.get("string")?;
    string.set("dump", Value::Nil)?;
    let text = lua.create_function(load_text)?;
    env.set("load", text.clone())?;
    env.set("loadstring", text)?;
    env.set("print", lua.create_function(super::log::print)?)?;
    env.set("_G", &env)?;
    // stored before `synth` loads to facilitate reuse
    lua.set_named_registry_value(REGISTRY, &env)?;
    let require: mlua::Function = globals.get(super::field::REQUIRE)?;
    let synth: Table = require.call(super::module::ROOT)?;
    let home = lua
        .app_data_ref::<super::chunks::Chunks>()
        .and_then(|chunks| chunks.home().map(std::path::Path::to_path_buf));
    super::folders::shadowed(&synth, home.as_deref())?;
    env.set(GLOBAL, synth)?;
    let strict = lua.create_table()?;
    strict.set("__index", lua.create_function(undefined)?)?;
    strict.set("__newindex", lua.create_function(assigned)?)?;
    env.set_metatable(Some(strict))?;
    Ok(env)
}

/// The one name the environment adds to Lua's own, as `vim` in Neovim.
const GLOBAL: &str = "synth";

/// `__index`: reading a name nothing defined. Lua's own answer is `nil`,
/// which hides a typo until the value is used far from it.
fn undefined(lua: &Lua, (_, name): (Value, Value)) -> mlua::Result<()> {
    Err(at_caller(
        lua,
        format!("undefined variable '{}'", name.to_string()?),
    ))
}

/// `__newindex`: assigning a global, which would leak between files.
fn assigned(lua: &Lua, (_, name, _): (Value, Value, Value)) -> mlua::Result<()> {
    let name = name.to_string()?;
    Err(at_caller(
        lua,
        format!("assigning global '{name}'; declare it with `local {name}`"),
    ))
}

/// `message` prefixed with the `file:line` of the Lua that triggered the
/// metamethod, as `error(message, 2)` would.
pub(super) fn at_caller(lua: &Lua, message: String) -> mlua::Error {
    // level 0 is the metamethod, 1 the code reading or writing the name
    let message = match super::at(lua, 1) {
        Some(place) => format!("{place}: {message}"),
        None => message,
    };
    mlua::Error::runtime(message)
}

/// `source` compiled as a text chunk that runs in the sandbox.
pub(super) fn chunk<'a>(
    lua: &'a Lua,
    source: impl AsChunk + 'a,
    name: &str,
) -> mlua::Result<Chunk<'a>> {
    Ok(lua
        .load(source)
        .set_name(name)
        .set_mode(ChunkMode::Text)
        .set_environment(environment(lua)?))
}

/// `load` and `loadstring`: a string, or a function returning pieces of
/// one, compiled as text into the sandbox. A failure is returned as
/// `nil, message`, as Lua's own do.
fn load_text(
    lua: &Lua,
    (source, name): (Value, Option<String>),
) -> mlua::Result<(Value, Option<String>)> {
    let source = match source {
        Value::String(text) => text.as_bytes().to_vec(),
        Value::Function(reader) => {
            let mut bytes = Vec::new();
            loop {
                match reader.call::<Option<mlua::LuaString>>(())? {
                    Some(piece) if !piece.as_bytes().is_empty() => {
                        bytes.extend_from_slice(&piece.as_bytes());
                    }
                    _ => break,
                }
            }
            bytes
        }
        other => {
            return Err(mlua::Error::runtime(format!(
                "bad argument #1 to 'load' (string or function expected, got {})",
                other.type_name()
            )))
        }
    };
    let name = name.unwrap_or_else(|| "=(load)".to_string());
    match chunk(lua, source, &name)?.into_function() {
        Ok(function) => Ok((Value::Function(function), None)),
        Err(error) => Ok((Value::Nil, Some(error.to_string()))),
    }
}
