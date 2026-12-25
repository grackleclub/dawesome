use super::*;

#[test]
fn a_missing_file_reads_as_none() {
    assert_eq!(
        read(Path::new("/nonexistent/dawesome/settings.lua")).unwrap(),
        None
    );
}

#[test]
fn a_config_runs_in_the_sandbox() {
    let config = resolve(
        Some((
            "return { input = { queue = rawget(_G, 'os') and 32 or 64 } }",
            "test",
        )),
        None,
    )
    .unwrap();
    assert_eq!(config.queue, 64);
}

#[test]
fn a_constructor_default_overrides_alone() {
    let source =
        "return { scene = { bpm_default = 90 }, osc = { position_mod = { depth_default = 0.5 } } }";
    let config = resolve(Some((source, "test")), None).unwrap();
    let built_in = resolve(None, None).unwrap().defaults;
    assert_eq!(
        config.defaults,
        DefaultsConfig {
            bpm: 90.0,
            position_mod_depth: 0.5,
            ..built_in
        }
    );
}

#[test]
fn an_empty_file_is_the_defaults() {
    assert_eq!(user("return {}").unwrap(), resolve(None, None).unwrap());
}

#[test]
fn the_mute_fade_is_read_in_ms() {
    let config = resolve(
        Some(("return { buffer = { mute_fade = 0.5 } }", "test")),
        None,
    )
    .unwrap();
    assert_eq!(config.mute_fade, Duration::from_micros(500));
}

#[test]
fn the_degrees_setting_is_tui_notes_degrees() {
    let config = user(&current("tui = { notes = { degrees = false } }")).unwrap();
    assert!(!config.tui.notes_degrees);
    let config = user(&current("tui = { notes = { degrees = true } }")).unwrap();
    assert!(config.tui.notes_degrees);
    let error = user(&current("tui = { keyboard = { degrees = true } }")).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::UnknownField { field, .. } if field == "keyboard"),
        "{:?}",
        error.kind()
    );
}
