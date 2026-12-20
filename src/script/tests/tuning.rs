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
    assert_eq!(hz(69), 432.0);
    // 19 steps up is one octave in 19-EDO
    assert!((hz(88) - 864.0).abs() < 0.01);
}

/// A scene whose tuning is `tuning`, a Lua expression.
fn with_tuning(tuning: &str, rate: u32) -> Result<Scene, Error> {
    let source = format!(
        r#"
        return daw.scene({{ tuning = {tuning} }})
        "#
    );
    load_source(&source, "test", rate)
}

/// Hz for every MIDI note under `tuning`.
fn table(tuning: &str) -> Vec<f32> {
    let scene = with_tuning(tuning, 48000).unwrap();
    (0..128).map(|note| scene.freqs.hz(note).unwrap()).collect()
}

#[test]
fn equal_a440_sounds_as_the_tuning_it_replaced() {
    // what the old `equal` builder computed, before temperament split out
    let before: Vec<f32> = (0..128)
        .map(|note| (440.0 * 2f64.powf((f64::from(note) - 69.0) / 12.0)) as f32)
        .collect();
    assert_eq!(table("daw.tuning.equal_a440"), before);
}

#[test]
fn equal_temperament_sounds_the_same_for_any_root() {
    let root = |root| {
        table(&format!(
            "daw.tuning({{ temperament = daw.temperament.equal_12, \
             reference = {{ note = 69, hz = 440 }}, root = {root} }})"
        ))
    };
    let c = root(60);
    for other in [0, 62, 69, 127] {
        for (a, b) in c.iter().zip(root(other)) {
            assert!((f64::from(*a) / f64::from(b) - 1.0).abs() < 1e-6);
        }
    }
}

#[test]
fn just_a440_counts_ratios_from_c4_with_a4_exact() {
    let hz = table("daw.tuning.just_a440");
    assert_eq!(hz[69], 440.0);
    // A is C's major sixth, 5/3, so C4 is 440 / (5/3)
    assert!((hz[60] - 264.0).abs() < 1e-3);
    assert!((hz[64] - 330.0).abs() < 1e-3);
    assert!((hz[67] - 396.0).abs() < 1e-3);
    assert!((hz[72] - 528.0).abs() < 1e-3);
    assert!((hz[48] - 132.0).abs() < 1e-3);
}

#[test]
fn a_root_moves_where_the_ratios_count_from() {
    let hz = table(
        "daw.tuning({ temperament = daw.temperament.just_12, \
         reference = { note = 69, hz = 440 }, root = 62 })",
    );
    assert_eq!(hz[69], 440.0);
    // A is D's perfect fifth, 3/2
    assert!((f64::from(hz[62]) - 440.0 / 1.5).abs() < 1e-3);
    // F♯ is D's major third, 5/4
    assert!((f64::from(hz[66]) - 440.0 / 1.5 * 1.25).abs() < 1e-3);
}

#[test]
fn an_equal_temperament_can_repeat_at_another_period() {
    let hz = table(
        "daw.tuning({ temperament = daw.temperament.equal(13, 3), \
         reference = { note = 69, hz = 440 } })",
    );
    assert!((hz[82] - 1320.0).abs() < 1e-2);
    assert!((f64::from(hz[56]) - 440.0 / 3.0).abs() < 1e-3);
}

#[test]
fn equal_temperament_is_clean_at_48k() {
    let scene = with_tuning("daw.tuning.equal_a440", 48000).unwrap();
    assert!(
        scene.tuning_diagnostics.is_empty(),
        "{:?}",
        scene.tuning_diagnostics
    );
    assert!(scene.clean());
}

#[test]
fn notes_above_nyquist_warn_with_their_range() {
    // equal temperament reaches 12.5 kHz at note 127, over 8 kHz's Nyquist
    let scene = with_tuning("daw.tuning.equal_a440", 16000).unwrap();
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
    // a fifth per note leaves only the reference above 24 kHz
    let scene = with_tuning(
        "daw.tuning({ temperament = daw.temperament.equal(1, 1.5), \
         reference = { note = 127, hz = 30000 } })",
        48000,
    )
    .unwrap();
    assert!(
        matches!(
            scene.tuning_diagnostics[0].kind,
            DiagnosticKind::AboveNyquist {
                first: 127,
                last: 127,
                count: 1,
                ..
            }
        ),
        "{}",
        scene.tuning_diagnostics[0]
    );
}

#[test]
fn a_just_tuning_follows_each_note_root() {
    let scene = load_source(
        "return daw.scene({ tuning = daw.tuning.just_a440, key = daw.scale.ionian:on(62) })",
        "test",
        48000,
    )
    .unwrap();
    let hz = |note, root| f64::from(scene.freqs.hz_at(note, root).unwrap());
    // from D, A is a pure fifth: D4 = 440 / (3/2), F♯ its pure third
    assert!((hz(62, 62) - 440.0 / 1.5).abs() < 1e-3);
    assert!((hz(66, 62) - 440.0 / 1.5 * 1.25).abs() < 1e-3);
    // from C, F♯ is 45/32 above C4 = 264
    assert!((hz(66, 60) - 264.0 * 45.0 / 32.0).abs() < 1e-3);
    assert_eq!(hz(69, 60), 440.0);
    assert_eq!(hz(69, 62), 440.0);
    // a note in no key counts from the scene's tonic
    assert_eq!(scene.freqs.hz(66), scene.freqs.hz_at(66, 62));
}

#[test]
fn a_fixed_root_ignores_the_note_root() {
    let scene = load_source(
        "return daw.scene({ tuning = daw.tuning({ temperament = daw.temperament.just_12, \
         reference = { note = 69, hz = 440 }, root = 60 }) })",
        "test",
        48000,
    )
    .unwrap();
    assert_eq!(scene.freqs.hz_at(66, 62), scene.freqs.hz_at(66, 60));
}

#[test]
fn equal_temperament_bakes_one_row_and_just_one_per_root() {
    let rows = |tuning: &str| {
        let source = format!("return daw.scene({{ tuning = daw.tuning.{tuning} }})");
        load_source(&source, "test", 48000)
            .unwrap()
            .freqs
            .rows()
            .len()
    };
    assert_eq!(rows("equal_a440"), 1);
    assert_eq!(rows("just_a440"), 12);
}
