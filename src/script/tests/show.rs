//! A scene's `show`, over the settings' default for voices.

use super::*;
use crate::graph::Monitor;

fn with_show(show: &str) -> Result<Scene, Error> {
    let source = format!(
        r"
        local morph = daw.instrument.morph
        local other = daw.instrument({{}})
        local keys = daw.input.keyboard({{}})
        keys:connect(morph)
        keys:connect(other)
        return daw.scene({{ input = {{ keys }}, show = {show} }})
        "
    );
    load_source(&source, "test", 48000)
}

fn index(scene: &Scene, label: &str) -> usize {
    scene
        .reports
        .iter()
        .position(|(name, _)| name == label)
        .unwrap()
}

#[test]
fn no_show_names_no_instrument() {
    let source = "return daw.scene({ input = { daw.input.keyboard({}) } })";
    assert!(load_source(source, "test", 48000).unwrap().show.is_empty());
}

#[test]
fn show_names_an_instrument_by_its_value() {
    let scene = with_show("{ [morph] = { daw.monitor.tuner, daw.monitor.peak } }").unwrap();
    // oscilloscope, spectrum, peak, peak_history, tuner
    assert_eq!(
        scene.show,
        [(index(&scene, "morph"), [false, false, true, false, true])]
    );
}

#[test]
fn an_empty_list_shows_nothing() {
    let scene = with_show("{ [other] = {} }").unwrap();
    assert_eq!(scene.show.len(), 1);
    assert_eq!(scene.show[0].1, [false; Monitor::COUNT]);
}

#[test]
fn a_key_that_is_not_an_instrument_of_the_scene_fails() {
    for key in [
        "daw.monitor.peak",
        r#""morph""#,
        // built, but never played
        "daw.instrument({})",
    ] {
        let error = with_show(&format!("{{ [{key}] = {{ daw.monitor.peak }} }}"))
            .err()
            .expect(key);
        assert!(
            matches!(error.kind(), ErrorKind::ShowKey { .. }),
            "{key}: {:?}",
            error.kind()
        );
    }
}

#[test]
fn a_value_that_is_not_a_list_of_monitors_fails() {
    for (value, got) in [
        (r#"{ "t" }"#, r#""t""#),
        ("{ daw.monitor.peak, daw.output.audio }", "daw.output.audio"),
        ("daw.monitor.peak", "daw.monitor.peak"),
    ] {
        let error = with_show(&format!("{{ [morph] = {value} }}"))
            .err()
            .expect(value);
        assert!(
            matches!(error.kind(), ErrorKind::ShowMonitor { got: shown } if shown == got),
            "{value}: {:?}",
            error.kind()
        );
    }
}
