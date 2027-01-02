use super::*;

#[test]
fn an_editor_is_split_on_whitespace() {
    assert!(user("return { editor = '' }").unwrap().editor.is_empty());
    let config = user("return { editor = ' code  --wait ' }").unwrap();
    assert_eq!(config.editor, ["code", "--wait"]);
}

#[test]
fn the_template_loads_as_the_defaults() {
    let template = template().unwrap();
    assert_eq!(user(&template).unwrap(), resolve(None, None).unwrap());
    assert!(!outdated_in(&template, "test", None).unwrap());
}

#[test]
fn the_tuner_interval_is_set_in_ms() {
    let config = user("return { monitor = { tuner = { detect_interval = 250 } } }").unwrap();
    assert_eq!(
        config.tui.monitor_tuner_interval,
        Duration::from_millis(250)
    );
}

#[test]
fn a_file_changes_only_what_it_sets() {
    let config =
        user("return { input = { queue = 512 }, tui = { meter = { floor = -90 } } }").unwrap();
    let defaults = resolve(None, None).unwrap();

    assert_eq!(config.queue, 512);
    assert_eq!(config.tui.meter_floor_db, -90.0);
    // the rest of `tui` is merged, not replaced
    assert_eq!(config.tui.poll, defaults.tui.poll);
    assert_eq!(config.tui.meter_fall, defaults.tui.meter_fall);
    assert_eq!(config.buffer, defaults.buffer);
}

#[test]
fn a_nested_budget_changes_only_what_it_sets() {
    let defaults = resolve(None, None).unwrap();
    let built_in = defaults.tui.render_budget;
    // neither the built-in warn nor past the built-in danger
    let warn = (built_in.warn + built_in.danger) / 2.0;
    let source = format!(
        "return {{ tui = {{ meter = {{ latency = {{ render = {{ warn = {warn} }} }} }} }} }}"
    );
    let config = user(&source).unwrap();
    assert_eq!(config.tui.render_budget.warn, warn);
    assert_eq!(
        config.tui.render_budget.danger,
        defaults.tui.render_budget.danger
    );
    assert_eq!(config.tui.latency_window, defaults.tui.latency_window);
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
