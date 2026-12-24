use super::*;

fn definitions() -> String {
    write::meta(&lua(None).unwrap()).unwrap()
}

#[test]
fn the_definitions_name_each_class_for_its_path_after_its_fields() {
    let meta = definitions();
    assert!(meta.starts_with("-- settings.lua\n"), "{meta}");
    assert!(!meta.contains("class = "), "{meta}");
    let at = |line: &str| meta.find(line).unwrap_or_else(|| panic!("{line}\n{meta}"));
    assert!(at("---@class daw.ConfigTui\n") < at("---@class daw.Config\n"));
    assert!(at("---@class daw.ConfigTuiSource\n") < at("---@class daw.ConfigTui\n"));
    at("---@class daw.ConfigInputAudio\n");
    at("---@field render? daw.ConfigTuiMeterLatencyRender ms, pushed until the callback applied it\n");
    at("---@field queue? integer events each input's ring holds for the audio thread: the keyboard's, and one per MIDI port\n");
    at("---@field level? daw.log.level.debug|daw.log.level.info|daw.log.level.warn|daw.log.level.error the least severe event log.jsonl records; RUST_LOG and --log-level override it\n");
    at("---@field fps? daw.ConfigTuiFps the footer's frame rate, against the ideal 1000 / poll; colors are theme roles fps.*\n");

    at("---@field tui? daw.ConfigTui\n");
    at("---@field voice? daw.Monitor[] monitors each instrument shows at start, unless its scene's show names it\n");
    let template = template().unwrap();
    assert!(template.contains("\n---@type daw.Config\nreturn {\n"));
}

/// `.luarc.json` holding `source`, or none, against the folder `/d/meta`.
fn luarc_of(test: &str, source: Option<&str>) -> Luarc {
    let dir = scratch(test);
    let path = dir.join(".luarc.json");
    if let Some(source) = source {
        std::fs::write(&path, source).unwrap();
    }
    luarc(&path, &abs("/d/meta")).unwrap()
}

#[test]
fn a_missing_luarc_gets_the_runtime_and_the_folder() {
    let Luarc::Missing(source) = luarc_of("luarc-missing", None) else {
        panic!("not missing");
    };
    let json = settings(&source);
    assert_eq!(json["runtime.version"], "LuaJIT");
    assert_eq!(json["runtime.path"], settings(r#"["?.lua", "?/init.lua"]"#));
    let folder = abs("/d/meta").display().to_string();
    assert_eq!(json["workspace.library"], serde_json::json!([folder]));
}

#[test]
fn a_luarc_without_the_folder_gains_only_that_entry() {
    let folder = abs("/d/meta").display().to_string();
    for (source, library) in [
        (
            r#"{"runtime.version": "Lua 5.4", "workspace.library": ["/x"]}"#,
            "/workspace.library",
        ),
        (r#"{"runtime.version": "Lua 5.4"}"#, "/workspace.library"),
        (
            r#"{"runtime.version": "Lua 5.4", "workspace": {"library": ["/x"], "a": 1}}"#,
            "/workspace/library",
        ),
    ] {
        let Luarc::Lacks(added) = luarc_of("luarc-lacks", Some(source)) else {
            panic!("{source}: not lacking");
        };
        let (mut before, after) = (settings(source), settings(&added));
        match before.pointer_mut(library) {
            Some(serde_json::Value::Array(entries)) => entries.push(folder.clone().into()),
            _ => before[&library[1..]] = serde_json::json!([folder]),
        }
        assert_eq!(after, before, "{source}");
    }
}

#[test]
fn a_luarc_naming_the_folder_is_left() {
    let folder = serde_json::Value::String(abs("/d/meta/").display().to_string());
    for source in [
        format!(r#"{{"workspace.library": [{folder}]}}"#),
        format!(r#"{{"workspace": {{"library": ["/x", {folder}]}}}}"#),
    ] {
        assert_eq!(
            luarc_of("luarc-loads", Some(&source)),
            Luarc::Loads,
            "{source}"
        );
    }
}

#[test]
fn a_luarc_that_is_not_settings_is_an_error() {
    let dir = scratch("luarc-bad");
    let path = dir.join(".luarc.json");
    for source in ["{", "[]", r#"{"workspace.library": "/x"}"#] {
        std::fs::write(&path, source).unwrap();
        let error = luarc(&path, &abs("/d/meta")).unwrap_err();
        assert!(
            matches!(
                error.kind(),
                ErrorKind::Json { .. } | ErrorKind::Luarc { .. }
            ),
            "{source}: {error}"
        );
    }
}

#[test]
fn the_library_line_is_json() {
    let line = library_line(&abs("/d/meta"));
    let json = settings(&format!("{{{line}}}"));
    let folder = abs("/d/meta").display().to_string();
    assert_eq!(json["workspace.library"], serde_json::json!([folder]));
}

#[test]
fn a_config_sees_daw_as_a_global() {
    let source = "return { input = { queue = daw.scene and 32 or 64 } }";
    assert_eq!(resolve(Some((source, "test")), None).unwrap().queue, 32);
}
