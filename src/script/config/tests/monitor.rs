use super::*;
use crate::tree::Monitor;

#[test]
fn monitor_and_footer_defaults() {
    let tui = resolve(None).unwrap().tui;
    assert_eq!(tui.monitor_floor[Monitor::Scope as usize], (16, 2));
    assert_eq!(tui.monitor_floor[Monitor::Spectrum as usize], (16, 2));
    assert_eq!(tui.monitor_floor[Monitor::Tuner as usize], (5, 1));
    assert_eq!(tui.monitor_floor[Monitor::Gain as usize], (1, 1));
    assert_eq!(tui.monitor_show.voice, [false, false, true, false]);
    assert_eq!(tui.monitor_show.through, [false, false, true, false]);
    assert_eq!(tui.monitor_show.out, [false, false, true, false]);
    assert_eq!(tui.footer_fade, Duration::from_millis(4000));
    assert_eq!(tui.footer_flash, Duration::from_millis(600));
    assert_eq!(tui.footer_blink, Duration::from_millis(150));
    assert!(!tui.debug_visible);
}

#[test]
fn a_user_sets_a_floor_and_a_show() {
    let source =
        current("tui = { monitor = { floor = { tuner = { 9, 3 } }, show = { out = 's' } } }");
    let tui = user(&source).unwrap().tui;
    assert_eq!(tui.monitor_floor[Monitor::Tuner as usize], (9, 3));
    assert_eq!(tui.monitor_show.out, [false, true, false, false]);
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
fn a_floor_that_is_not_two_cells_is_an_error() {
    for floor in ["{ 9 }", "{ 'wide', 2 }", "{ 1, 2, 3 }"] {
        let source = current(&format!(
            "tui = {{ monitor = {{ floor = {{ scope = {floor} }} }} }}"
        ));
        let error = user(&source).unwrap_err();
        assert!(
            matches!(error.kind(), ErrorKind::MonitorFloor { field, .. }
                if field == "tui.monitor.floor.scope"),
            "{floor}: {:?}",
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
