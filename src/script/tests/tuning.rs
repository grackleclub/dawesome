use super::*;

#[test]
fn the_frequency_table_covers_every_midi_note() {
    let scene = one_instrument(10, 48000);
    let hz = |note| scene.freqs.hz(note).unwrap();
    assert!(scene.freqs.hz(127).is_some());
    assert!((hz(69) - 440.0).abs() < 0.01);
    assert!((hz(81) - 880.0).abs() < 0.01);
    assert!((hz(57) - 220.0).abs() < 0.01);
}

#[test]
fn a_scene_tuning_replaces_equal_temperament() {
    let scene = load_source(
        &case("a_scene_tuning_replaces_equal_temperament"),
        "test",
        48000,
    )
    .unwrap();
    let hz = |note| scene.freqs.hz(note).unwrap();
    assert!((hz(69) - 432.0).abs() < 0.01);
    // 19 steps up is one octave in 19-EDO
    assert!((hz(88) - 864.0).abs() < 0.01);
}

/// A scene whose tuning is `tuning`, a Lua function expression.
fn with_tuning(tuning: &str, rate: u32) -> Result<Scene, Error> {
    let source = format!(
        r#"
        return synth.scene({{ tuning = {tuning} }})
        "#
    );
    load_source(&source, "test", rate)
}

#[test]
fn equal_temperament_is_clean_at_48k() {
    let scene = with_tuning("synth.tuning.equal({})", 48000).unwrap();
    assert!(
        scene.tuning_diagnostics.is_empty(),
        "{:?}",
        scene.tuning_diagnostics
    );
    assert!(scene.clean());
}

#[test]
fn a_tuning_that_is_not_a_positive_finite_hz_is_named() {
    for (body, hz) in [
        ("math.huge", f64::INFINITY),
        ("0/0", f64::NAN),
        ("0", 0.0),
        ("-440", -440.0),
        // finite as a Lua number, but too large for the f32 table
        ("1e300", 1e300),
    ] {
        let tuning = format!("function(note) if note == 69 then return {body} end return 440 end");
        let error = with_tuning(&tuning, 48000).err().expect(body);
        assert!(
            matches!(error.kind(), ErrorKind::TuningHz { note: 69, hz: got }
                if *got == hz || got.is_nan() && hz.is_nan()),
            "{body}: {:?}",
            error.kind()
        );
    }
}

#[test]
fn notes_above_nyquist_warn_with_their_range() {
    // equal temperament reaches 12.5 kHz at note 127, over 8 kHz's Nyquist
    let scene = with_tuning("synth.tuning.equal({})", 16000).unwrap();
    assert!(!scene.clean());
    assert_eq!(
        scene.tuning_diagnostics[0].kind,
        DiagnosticKind::AboveNyquist {
            first: 120,
            last: 127,
            count: 8,
            nyquist: 8000.0,
            sample_rate: 16000,
        }
    );
}

#[test]
fn a_single_note_above_nyquist_is_named_alone() {
    let scene = with_tuning(
        "function(note) if note == 0 then return 30000 end return 440 end",
        48000,
    )
    .unwrap();
    assert!(
        matches!(
            scene.tuning_diagnostics[0].kind,
            DiagnosticKind::AboveNyquist {
                first: 0,
                last: 0,
                count: 1,
                ..
            }
        ),
        "{}",
        scene.tuning_diagnostics[0]
    );
}
