use super::*;

/// What `chunk` returns inside the sandbox of a state with the modules
/// registered, as a scene would see it.
fn sandboxed<T: mlua::FromLuaMulti>(chunk: &str) -> T {
    let lua = mlua::Lua::new();
    lua_register(&lua, None, None).unwrap();
    sandbox::chunk(&lua, chunk, "test").unwrap().eval().unwrap()
}

#[test]
fn package_cpath_is_not_searched() {
    let lua = mlua::Lua::new();
    lua_register(&lua, None, None).unwrap();
    let cpath: String = lua
        .load(case("package_cpath_is_not_searched"))
        .eval()
        .unwrap();
    assert_eq!(cpath, "");
}

#[test]
fn the_globals_table_is_the_sandbox() {
    let (same, io, package, version): (bool, mlua::Value, mlua::Value, mlua::Value) =
        sandboxed(&case("the_globals_table_is_the_sandbox"));
    assert!(same, "_G is not its own _G");
    assert!(io.is_nil(), "_G.io is reachable");
    assert!(package.is_nil(), "_G.package is reachable");
    assert!(version.is_nil(), "_VERSION is reachable");
}

#[test]
fn the_kept_globals_are_there() {
    for name in [
        "string.rep",
        "table.insert",
        "math.sin",
        "bit.band",
        "coroutine.wrap",
        "pairs",
        "pcall",
        "setmetatable",
        "unpack",
        "require",
        "load",
        "loadstring",
    ] {
        let found: mlua::Value = sandboxed(&format!("return {name}"));
        assert!(!found.is_nil(), "{name} is missing");
    }
}

#[test]
fn a_loaded_chunk_runs_in_the_sandbox() {
    let (io, os, pieces): (mlua::Value, mlua::Value, i64) =
        sandboxed(&case("a_loaded_chunk_runs_in_the_sandbox"));
    assert!(io.is_nil(), "load reached io");
    assert!(os.is_nil(), "loadstring reached os");
    assert_eq!(pieces, 2);
}

#[test]
fn load_rejects_a_binary_chunk() {
    let lua = mlua::Lua::new();
    lua_register(&lua, None, None).unwrap();
    let compiled = lua
        .load(case("load_rejects_a_binary_chunk"))
        .into_function()
        .unwrap()
        .dump(true);
    let load: mlua::Function = sandbox::environment(&lua).unwrap().get("load").unwrap();
    let (chunk, message): (mlua::Value, Option<String>) =
        load.call(lua.create_string(&compiled).unwrap()).unwrap();
    assert!(chunk.is_nil() && message.is_some());
    // the same chunk as text loads, so only the binary form is refused
    let text: mlua::Value = load.call(case("load_rejects_a_binary_chunk")).unwrap();
    assert!(text.is_function());
}

#[test]
fn a_module_from_disk_runs_in_the_sandbox() {
    load(&fixture("sandboxed"), 48000, None, &settings()).unwrap();
}
