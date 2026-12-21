use super::*;

#[test]
fn monitor_and_footer_defaults() {
    let tui = resolve(None).unwrap().tui;
    assert_eq!(tui.monitor_show.voice, [true, false, true, false]);
    assert_eq!(tui.monitor_show.through, [true, false, true, true]);
    assert_eq!(tui.monitor_show.out, [true, true, true, false]);
    assert_eq!(tui.footer_fade, Duration::from_millis(4000));
    assert_eq!(tui.footer_flash, Duration::from_millis(600));
    assert_eq!(tui.footer_blink, Duration::from_millis(150));
    assert!(tui.diagnostics_visible);
}

#[test]
fn a_user_sets_a_show() {
    let source = current("tui = { monitor = { show = { out = 's' } } }");
    let tui = user(&source).unwrap().tui;
    assert_eq!(tui.monitor_show.out, [false, true, false, false]);
}

#[test]
fn a_user_hides_the_diagnostics_pane_at_start() {
    let source = current("tui = { diagnostics = { visible = false } }");
    assert!(!user(&source).unwrap().tui.diagnostics_visible);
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
fn a_show_letter_outside_osgt_is_an_error() {
    let source = current(r#"tui = { monitor = { show = { voice = "ox" } } }"#);
    let error = user(&source).unwrap_err();
    assert!(
        matches!(error.kind(), ErrorKind::MonitorShow { field, .. }
            if field == "tui.monitor.show.voice"),
        "{:?}",
        error.kind()
    );
}

#[test]
fn a_user_sets_the_blink() {
    let source = current("tui = { footer = { blink = 250 } }");
    let tui = user(&source).unwrap().tui;
    assert_eq!(tui.footer_blink, Duration::from_millis(250));
}
