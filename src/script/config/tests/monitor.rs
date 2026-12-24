use super::*;

#[test]
fn monitor_and_footer_defaults() {
    let tui = resolve(None, None).unwrap().tui;
    assert_eq!(tui.monitor_show.voice, [true; 4]);
    assert_eq!(tui.monitor_show.through, [true; 4]);
    assert_eq!(tui.monitor_show.out, [true; 4]);
    assert_eq!(tui.footer_fade, Duration::from_millis(4000));
    assert_eq!(tui.footer_flash, Duration::from_millis(600));
    assert_eq!(tui.footer_blink, Duration::from_millis(150));
    assert!(!tui.diagnostics_visible);
}

#[test]
fn a_user_sets_a_show_by_monitor_values() {
    let source = current("tui = { show = { out = { daw.monitor.spectrograph }, voice = {} } }");
    let tui = user(&source).unwrap().tui;
    // oscilloscope, spectrograph, gain, tuner
    assert_eq!(tui.monitor_show.out, [false, true, false, false]);
    assert_eq!(tui.monitor_show.voice, [false; 4]);
    assert_eq!(tui.monitor_show.through, [true; 4]);
}

#[test]
fn a_user_shows_the_diagnostics_pane_at_start() {
    let source = current("tui = { diagnostics = { visible = true } }");
    assert!(user(&source).unwrap().tui.diagnostics_visible);
}

#[test]
fn the_debug_pane_setting_is_gone() {
    let source = current("tui = { debug = { visible = false } }");
    let error = user(&source).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::UnknownField { field, .. } if field == "debug"),
        "{:?}",
        error.kind()
    );
}

#[test]
fn a_monitor_floor_is_no_setting() {
    let source = current("monitor = { floor = { tuner = { 9, 3 } } }");
    let error = user(&source).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::UnknownField { field, .. } if field == "floor"),
        "{:?}",
        error.kind()
    );
}

#[test]
fn a_show_of_anything_but_monitor_values_is_an_error() {
    let source = current(r#"tui = { show = { voice = "og" } }"#);
    let error = user(&source).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::WrongType { expected: "a table", got }
            if got == "a string"),
        "{:?}",
        error.kind()
    );
    for (show, value) in [
        (r#"{ "o", "g" }"#, r#""o""#),
        ("{ daw.monitor.gain, daw.output.audio }", "daw.output.audio"),
    ] {
        let source = current(&format!("tui = {{ show = {{ voice = {show} }} }}"));
        let error = user(&source).unwrap_err();
        assert!(
            matches!(error.kind(), ErrorKind::MonitorShow { field, got }
                if field == "tui.show.voice" && got == value),
            "{show}: {:?}",
            error.kind()
        );
    }
}

#[test]
fn a_user_sets_the_blink() {
    let source = current("tui = { footer = { blink = 250 } }");
    let tui = user(&source).unwrap().tui;
    assert_eq!(tui.footer_blink, Duration::from_millis(250));
}

#[test]
fn a_gain_warn_is_read_in_dbfs() {
    let source = current("monitor = { gain = { warn = -12 } }");
    assert_eq!(user(&source).unwrap().tui.monitor_gain_warn_db, -12.0);
}

#[test]
fn a_gain_warn_out_of_bounds_is_an_error_at_its_path() {
    for warn in ["-61", "1", "'loud'"] {
        let source = current(&format!("monitor = {{ gain = {{ warn = {warn} }} }}"));
        let error = user(&source).unwrap_err();
        assert!(
            matches!(
                error.kind(),
                ErrorKind::OutOfRange { .. } | ErrorKind::WrongType { .. }
            ),
            "{warn}: {:?}",
            error.kind()
        );
        assert_eq!(
            error.path().last(),
            Some(&PathSegment::Field("warn".to_string())),
            "{warn}"
        );
    }
}

#[test]
fn tuner_tolerances_are_read_in_cents() {
    let source = current("monitor = { tuner = { exact = 0.5, near = 3, off = 20 } }");
    let tolerances = user(&source).unwrap().tui.monitor_tuner_tolerances;
    assert_eq!(
        (tolerances.exact, tolerances.near, tolerances.off),
        (0.5, 3.0, 20.0)
    );
}

#[test]
fn tuner_tolerances_out_of_order_are_an_error() {
    for tuner in ["exact = 5, near = 5", "near = 20, off = 15", "exact = 6"] {
        let source = current(&format!("monitor = {{ tuner = {{ {tuner} }} }}"));
        let error = user(&source).unwrap_err();
        assert!(
            matches!(error.kind(), ErrorKind::ConfigOrder { .. }),
            "{tuner}: {:?}",
            error.kind()
        );
    }
}

#[test]
fn a_tuner_knee_is_read_in_cents_and_zero_is_allowed() {
    for knee in [0.0, 12.0, 100.0] {
        let source = current(&format!("monitor = {{ tuner = {{ knee = {knee} }} }}"));
        assert_eq!(user(&source).unwrap().tui.monitor_tuner_knee, knee);
    }
    let source = current("monitor = { tuner = { knee = 101 } }");
    let error = user(&source).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::OutOfRange { .. }),
        "{:?}",
        error.kind()
    );
}

#[test]
fn the_tuners_scale_and_detection_are_read() {
    let source = current(
        "monitor = { tuner = { span = 30, pill_inset = 0, tick = 20, tick_inner = 0, window = 200, \
         clarity = 0.7, harmonic = 0.95, floor = -45 } }",
    );
    let tui = user(&source).unwrap().tui;
    assert_eq!(tui.monitor_tuner_span, 30.0);
    assert_eq!(tui.monitor_tuner_pill_inset, 0);
    assert_eq!(
        (tui.monitor_tuner_ticks.major, tui.monitor_tuner_ticks.inner),
        (20, 0)
    );
    assert_eq!(tui.monitor_tuner_window, Duration::from_millis(200));
    assert_eq!(tui.monitor_tuner_clarity, 0.7);
    assert_eq!(tui.monitor_tuner_harmonic, 0.95);
    assert_eq!(tui.monitor_tuner_floor_db, -45.0);
}

#[test]
fn the_tuners_settings_out_of_bounds_are_an_error() {
    for tuner in [
        "span = 5",
        "span = 101",
        "pill_inset = 21",
        "pill_inset = 1.5",
        "tick = 51",
        "tick_inner = 2.5",
        "window = 5",
        "clarity = 1.1",
        "harmonic = -0.1",
        "floor = 1",
    ] {
        let source = current(&format!("monitor = {{ tuner = {{ {tuner} }} }}"));
        assert!(user(&source).is_err(), "{tuner}");
    }
}
