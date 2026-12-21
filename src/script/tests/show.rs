//! A scene's `show`: the monitors an instrument's node shows at start, over
//! the settings' default for voices.

use super::*;

/// A scene playing morph and another voice from the keyboard, with `show`
/// written as `show`.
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
    let scene = with_show("{ [morph] = { daw.monitor.tuner, daw.monitor.gain } }").unwrap();
    // oscilloscope, spectrograph, gain, tuner
    assert_eq!(
        scene.show,
        [(index(&scene, "morph"), [false, false, true, true])]
    );
}

#[test]
fn an_empty_list_shows_nothing() {
    let scene = with_show("{ [other] = {} }").unwrap();
    assert_eq!(scene.show.len(), 1);
    assert_eq!(scene.show[0].1, [false; 4]);
}

#[test]
fn a_key_that_is_not_an_instrument_of_the_scene_fails() {
    for key in [
        "daw.monitor.gain",
        r#""morph""#,
        // built, but the scene never plays it
        "daw.instrument({})",
    ] {
        let error = with_show(&format!("{{ [{key}] = {{ daw.monitor.gain }} }}"))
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
        ("{ daw.monitor.gain, daw.output.audio }", "daw.output.audio"),
        ("daw.monitor.gain", "daw.monitor.gain"),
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
