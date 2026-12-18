use super::*;

#[test]
fn an_empty_file_rebuilds_as_the_template() {
    assert_eq!(rebuilt("return {}"), template().unwrap());
}

#[test]
fn a_rebuilt_file_loads_as_the_user_file_did() {
    for source in [
        "return { input = { queue = 512 } }",
        "return { version = '0.0.1', buffer = { size = 128 } }",
        "return { tui = { meter_floor = -90, poll = 8.5 } }",
        "return { tui = { meter_latency = { render = { warn = 6 }, ceil = 50 } } }",
        "return { tui = { meter_fps = { danger = 12 } } }",
        "return { tui = { source = { channel = 2 }, spectrum = { size = 8192 } } }",
        "return { log = { level = synth.log.level.warn, size = 0, strict = true } }",
        // needs all 17 digits to read back the same
        "return { tui = { scope = { cycles = 1 / 3 } } }",
        "return { editor = 'code --wait' }",
        "return { editor = '~/a\\nb\\t\\\\c' }",
        "local floor = -48 return { tui = { meter_floor = floor, spectrum = { floor = floor * 2 } } }",
    ] {
        let rebuilt = rebuilt(source);
        assert!(!outdated_in(&rebuilt, "test").unwrap(), "{rebuilt}");
        assert_eq!(
            user(&rebuilt).unwrap(),
            user(source).unwrap(),
            "{source}\n{rebuilt}"
        );
    }
}

#[test]
fn a_rebuilt_file_writes_values_in_place() {
    let rebuilt = rebuilt(
        "-- mine\nreturn { input = { queue = 512 }, tui = { meter_latency = { render = { warn = 6 } } } }",
    );
    assert!(!rebuilt.contains("-- mine"), "{rebuilt}");
    assert!(
        rebuilt.contains("\t\tqueue = 512, -- events each input's ring holds"),
        "{rebuilt}"
    );
    assert!(
        rebuilt.contains(
            "\t\t\trender = { -- ms, pushed until the callback applied it\n\
             \t\t\t\twarn = 6, -- where a reading turns yellow\n\
             \t\t\t\t-- danger = 10, -- where it turns red\n\
             \t\t\t},"
        ),
        "{rebuilt}"
    );
    assert!(
        rebuilt.contains("\t\t-- size = 0, -- frames per callback"),
        "{rebuilt}"
    );
    assert!(
        rebuilt.contains(&format!("\tversion = \"{}\",", built_in())),
        "{rebuilt}"
    );
}

#[test]
fn a_rebuilt_editor_is_uncommented() {
    let rebuilt = rebuilt("return { editor = 'my \"editor\"' }");
    assert!(
        rebuilt.contains("\teditor = \"my \\\"editor\\\"\", -- editor after"),
        "{rebuilt}"
    );
    assert!(!rebuilt.contains("-- editor ="), "{rebuilt}");
}

#[test]
fn an_editor_is_split_on_whitespace() {
    assert!(resolve(None).unwrap().editor.is_empty());
    let config = user("return { editor = ' code  --wait ' }").unwrap();
    assert_eq!(config.editor, ["code", "--wait"]);
}

#[test]
fn the_template_loads_as_the_defaults() {
    let template = template().unwrap();
    assert_eq!(user(&template).unwrap(), resolve(None).unwrap());
    assert!(!outdated_in(&template, "test").unwrap());
}

#[test]
fn a_value_with_no_option_is_not_written() {
    let lua = lua().unwrap();
    let set = write::values(&lua, &lua.create_table().unwrap(), "test").unwrap();
    assert!(set.is_empty());
    let unknown = lua.load("return { tui = { pol = 16 } }").eval().unwrap();
    let set = write::values(&lua, &unknown, "test").unwrap();
    assert!(write::write(&lua, set, "test").is_err());
}

#[test]
fn a_file_that_does_not_load_is_not_rebuilt() {
    assert!(rebuild("return { input = { queue = 8 } }", "test")
        .and_then(|rebuilt| rebuilt.text)
        .is_err());
}

#[test]
fn a_file_changes_only_what_it_sets() {
    let config = user("return { input = { queue = 512 }, tui = { meter_floor = -90 } }").unwrap();
    let defaults = resolve(None).unwrap();

    assert_eq!(config.queue, 512);
    assert_eq!(config.tui.meter_floor_db, -90.0);
    // the rest of `tui` is merged, not replaced
    assert_eq!(config.tui.poll, defaults.tui.poll);
    assert_eq!(config.tui.meter_hold, defaults.tui.meter_hold);
    assert_eq!(config.buffer, defaults.buffer);
}

#[test]
fn a_nested_budget_changes_only_what_it_sets() {
    let config = user("return { tui = { meter_latency = { render = { warn = 6 } } } }").unwrap();
    let defaults = resolve(None).unwrap();
    assert_eq!(config.tui.render_budget.warn, 6.0);
    assert_eq!(
        config.tui.render_budget.danger,
        defaults.tui.render_budget.danger
    );
    assert_eq!(config.tui.latency_window, defaults.tui.latency_window);
}

#[test]
fn a_rebuild_drops_options_this_version_no_longer_has_and_names_them() {
    let source = "return { version = '0.0.1', input = { queue = 512 }, buffer_frames = 64, \
                  output = { audio = { watchdog = { retry_min = 200 } } } }";
    let rebuilt = rebuild(source, "test").unwrap();
    let text = rebuilt.text.unwrap();
    assert!(text.contains("\t\tqueue = 512,"), "{text}");
    assert!(!text.contains("buffer_frames"), "{text}");
    assert!(!text.contains("retry_min"), "{text}");
    assert_eq!(
        rebuilt.dropped,
        ["buffer_frames", "output.audio.watchdog.retry_min"]
    );
}

#[test]
fn a_rebuild_that_fails_after_pruning_still_names_what_it_dropped() {
    let source = "return { version = '0.0.1', input = { queue = 8 }, buffer_frames = 64 }";
    let rebuilt = rebuild(source, "test").unwrap();
    assert_eq!(rebuilt.dropped, ["buffer_frames"]);
    assert!(rebuilt.text.is_err());
}

#[test]
fn loading_an_old_file_with_an_unknown_option_still_fails() {
    let error = inner(user("return { version = '0.0.1', buffer_frames = 64 }").unwrap_err());
    assert!(
        matches!(error.kind(), ErrorKind::UnknownField { field, .. } if field == "buffer_frames"),
        "{:?}",
        error.kind()
    );
}
