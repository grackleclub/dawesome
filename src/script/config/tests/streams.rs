use super::*;

#[test]
fn an_unknown_stream_names_the_streams() {
    let error = user(&current("tui = { source = { stream = 'output' } }")).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::UnknownStream { stream, expected }
            if stream == "\"output\"" && expected == "synth.input.audio, synth.output.audio"),
        "{:?}",
        error.kind()
    );
}

#[test]
fn an_old_output_stream_loads_as_output_audio() {
    let dir = scratch("old-stream");
    let custom = dir.join("synth");
    std::fs::create_dir_all(&custom).unwrap();
    let old = "return { tui = { source = { stream = 'output', channel = 1 } } }";
    std::fs::write(custom.join("settings.lua"), old).unwrap();
    let config = config_in(&unix(Some(dir.to_str().unwrap()), None)).unwrap();
    assert_eq!(config.tui.source_stream, StreamName::OutputAudio);
    assert_eq!(config.tui.source_channel, 1);
    assert_eq!(config.custom, Some(custom));
}

#[test]
fn an_old_file_that_still_fails_says_it_is_out_of_date() {
    let error = user("return { tui = { source = { stream = 'nope' } } }").unwrap_err();
    let ErrorKind::ConfigOutdated { name, source } = error.kind() else {
        panic!("{:?}", error.kind());
    };
    assert_eq!(name, "test");
    assert!(
        matches!(source.kind(), ErrorKind::UnknownStream { stream, .. } if stream == "\"nope\""),
        "{:?}",
        source.kind()
    );
    let error = user(&current("tui = { source = { stream = 'nope' } }")).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::UnknownStream { .. }),
        "{:?}",
        error.kind()
    );
}

#[test]
fn an_old_output_stream_rebuilds_as_output_audio_and_loads() {
    let old = "return { tui = { source = { stream = 'output', channel = 1 } } }";
    let rebuilt = rebuilt(old);
    assert!(
        rebuilt.contains("\tstream = synth.output.audio, -- "),
        "{rebuilt}"
    );
    let config = resolve(Some((&rebuilt, "test"))).unwrap();
    assert_eq!(config.tui.source_stream, StreamName::OutputAudio);
    assert_eq!(config.tui.source_channel, 1);
}

/// `source`'s table after `list`'s changes since `since`, as Lua sees it,
/// read back through `get`, a chunk given the table as `...`.
fn migrated(list: &str, source: &str, since: Option<&str>, get: &str) -> String {
    let lua = lua().unwrap();
    let list: mlua::Table = lua.load(list).eval().unwrap();
    let table: mlua::Table = lua.load(source).eval().unwrap();
    let since = since.map(|since| semver::Version::parse(since).unwrap());
    migrate::apply(&lua, &list, &table, since.as_ref()).unwrap();
    lua.load(get).call::<String>(table).unwrap()
}

/// The stream as text: a constant by its path.
const STREAM: &str = r#"local t = ...
local s = t.tui.source.stream
local meta = type(s) == "table" and getmetatable(s)
return meta and meta.constant or tostring(s)"#;

/// `source`'s stream after the built-in changes since `since`.
fn built_in_migrated(source: &str, since: Option<&semver::Version>) -> String {
    let lua = lua().unwrap();
    let list = migrate::list(&lua).unwrap();
    let table: mlua::Table = lua.load(source).eval().unwrap();
    migrate::apply(&lua, &list, &table, since).unwrap();
    lua.load(STREAM).call::<String>(table).unwrap()
}

#[test]
fn the_old_stream_strings_become_constants() {
    for (old, constant) in [
        ("output", "synth.output.audio"),
        ("capture", "synth.input.audio"),
    ] {
        let source = format!("return {{ tui = {{ source = {{ stream = '{old}' }} }} }}");
        assert_eq!(built_in_migrated(&source, None), constant);
    }
}

#[test]
fn a_constant_is_known_by_identity_not_by_shape() {
    let error = user(&current("tui = { source = { stream = {} } }")).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::UnknownStream { stream, .. } if stream == "a table"),
        "{:?}",
        error.kind()
    );
    let config = user(&current(
        "tui = { source = { stream = synth.input.audio } }",
    ))
    .unwrap();
    assert_eq!(config.tui.source_stream, StreamName::InputAudio);
}

#[test]
fn a_current_file_is_untouched() {
    let source = "return { tui = { source = { stream = 'output' } } }";
    assert_eq!(built_in_migrated(source, Some(&built_in())), "output");
}

const STACKED: &str = r#"return {
    { "0.21.0", { { rename = "tui.source.stream", from = "output", to = "output.audio" } } },
    { "0.22.0", {
        { rename = "tui.source.stream", from = "output.audio", to = "out" },
        { move = "tui.source.stream", to = "tui.scope.stream" },
    } },
}"#;

const MOVED: &str = "local t = ... return tostring(t.tui.source.stream) .. ' ' .. tostring(t.tui.scope and t.tui.scope.stream)";

#[test]
fn later_entries_stack_on_earlier_ones() {
    let old = "return { tui = { source = { stream = 'output' } } }";
    assert_eq!(migrated(STACKED, old, None, MOVED), "nil out");
    let mid = "return { tui = { source = { stream = 'output.audio' } } }";
    assert_eq!(migrated(STACKED, mid, Some("0.21.0"), MOVED), "nil out");
    assert_eq!(
        migrated(STACKED, mid, Some("0.22.0"), MOVED),
        "output.audio nil"
    );
}

#[test]
fn a_rename_leaves_other_values_and_missing_options_alone() {
    let other = "return { tui = { source = { stream = 'mic' } } }";
    assert_eq!(built_in_migrated(other, None), "mic");
    let get = "local t = ... return tostring(t.tui)";
    assert_eq!(migrated(STACKED, "return {}", None, get), "nil");
}

#[test]
fn the_built_in_changes_are_in_order_and_released_by_the_options() {
    let lua = lua().unwrap();
    let list = migrate::list(&lua).unwrap();
    let mut last: Option<semver::Version> = None;
    for release in list.sequence_values::<mlua::Table>() {
        let text: String = release.unwrap().get(1).unwrap();
        let version = semver::Version::parse(&text).unwrap();
        assert!(last.as_ref().is_none_or(|last| *last < version), "{text}");
        assert!(version <= built_in(), "{text}");
        last = Some(version);
    }
    assert!(last.is_some());
}
