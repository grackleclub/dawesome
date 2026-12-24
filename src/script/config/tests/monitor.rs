use super::*;
use crate::graph::Monitor;

#[test]
fn monitor_and_footer_defaults() {
    let tui = resolve(None, None).unwrap().tui;
    // all but the peak history, which only the output shows
    let most = [true, true, true, false, true];
    assert_eq!(tui.monitor_show.voice, most);
    assert_eq!(tui.monitor_show.through, most);
    assert_eq!(tui.monitor_show.out, [true; Monitor::COUNT]);
    assert_eq!(tui.footer_fade, Duration::from_millis(4000));
    assert_eq!(tui.footer_flash, Duration::from_millis(600));
    assert_eq!(tui.footer_blink, Duration::from_millis(150));
    assert!(!tui.diagnostics_visible);
}

#[test]
fn a_user_sets_a_show_by_monitor_values() {
    let source =
        current("tui = { monitor = { show = { out = { daw.monitor.spectrum }, voice = {} } } }");
    let tui = user(&source).unwrap().tui;
    // oscilloscope, spectrum, peak, peak_history, tuner
    assert_eq!(tui.monitor_show.out, [false, true, false, false, false]);
    assert_eq!(tui.monitor_show.voice, [false; Monitor::COUNT]);
    assert_eq!(tui.monitor_show.through, [true, true, true, false, true]);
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
    let source = current("tui = { monitor = { floor = { tuner = { 9, 3 } } } }");
    let error = user(&source).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::UnknownField { field, .. } if field == "floor"),
        "{:?}",
        error.kind()
    );
}

#[test]
fn a_show_of_anything_but_monitor_values_is_an_error() {
    let source = current(r#"tui = { monitor = { show = { voice = "og" } } }"#);
    let error = user(&source).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::WrongType { expected: "a table", got }
            if got == "a string"),
        "{:?}",
        error.kind()
    );
    for (show, value) in [
        (r#"{ "o", "g" }"#, r#""o""#),
        ("{ daw.monitor.peak, daw.output.audio }", "daw.output.audio"),
    ] {
        let source = current(&format!(
            "tui = {{ monitor = {{ show = {{ voice = {show} }} }} }}"
        ));
        let error = user(&source).unwrap_err();
        assert!(
            matches!(error.kind(), ErrorKind::MonitorShow { field, got }
                if field == "tui.monitor.show.voice" && got == value),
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
fn a_peak_warn_is_read_in_dbfs() {
    let source = current("tui = { monitor = { peak_warn = -12 } }");
    assert_eq!(user(&source).unwrap().tui.monitor_peak_warn_db, -12.0);
}

#[test]
fn a_peak_warn_out_of_bounds_is_an_error_at_its_path() {
    for warn in ["-61", "1", "'loud'"] {
        let source = current(&format!("tui = {{ monitor = {{ peak_warn = {warn} }} }}"));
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
            Some(&PathSegment::Field("peak_warn".to_string())),
            "{warn}"
        );
    }
}
