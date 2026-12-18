use super::*;

#[test]
fn constructors_fill_in_the_settings_defaults() {
    let mut config = settings();
    config.defaults = crate::spec::DefaultsConfig {
        bpm: 90.0,
        voice_count: 3,
        note_duration: 2.0,
        note_velocity: 64,
        sequence_division: 4.0,
        sequence_loop: 2,
        lfo_rate: 5.0,
        position_mod_depth: 0.5,
        filter_resonance: 0.75,
        filter_gain: 6.0,
        keyboard: crate::spec::KeyboardDefaults {
            velocity: 80,
            gate: 150.0,
            autorepeat_threshold: 70.0,
            doubletap_threshold: 300.0,
            octave: 1,
            octave_low: 4,
            octave_high: 5,
        },
    };
    let source = case("constructors_fill_in_the_settings_defaults");
    let scene = load_in(&source, "test", 48000, None, None, &config).unwrap();
    assert_eq!(scene.bpm, 90.0);
    let instrument = &scene.timeline.instruments[0];
    assert_eq!(instrument.voice_count(), 3);
    let lfo = instrument.wave().position_mod.as_ref().unwrap();
    assert_eq!((lfo.rate, lfo.depth), (5.0, 0.5));
    let report = scene.filter_report.as_ref().unwrap();
    assert_eq!((report.resonance, report.gain), (Some(0.75), Some(6.0)));
    let sequence = &scene.sequences[0];
    assert_eq!((sequence.division, sequence.loops), (4.0, 2));
    match scene.timeline.events[0].1 {
        crate::spec::Event::NoteOn { velocity, .. } => assert_eq!(velocity, 64),
        _ => panic!("expected a note on first"),
    }
    let off = scene
        .timeline
        .events
        .iter()
        .find(|(_, event)| matches!(event, crate::spec::Event::NoteOff { .. }));
    // two steps of a sixteenth at 90 bpm
    let step = 48000.0 * 60.0 / 90.0 / 4.0;
    assert_eq!(off.map(|(at, _)| *at as f64), Some(2.0 * step));
    let keymap = &scene.keymap;
    assert_eq!(keymap.velocity, 80);
    assert_eq!(keymap.gate, std::time::Duration::from_millis(150));
    assert_eq!(keymap.autorepeat, std::time::Duration::from_millis(70));
    assert_eq!(keymap.doubletap, std::time::Duration::from_millis(300));
    assert_eq!(
        (keymap.octave, keymap.octave_low, keymap.octave_high),
        (1, 4, 5)
    );
}

#[test]
fn the_bake_settings_reach_the_scene() {
    let mut config = settings();
    config.bake = crate::spec::BakeConfig {
        table_size: 512,
        curve_points: 64,
        steal_glide: std::time::Duration::from_millis(9),
        cutoff_glide: std::time::Duration::from_millis(20),
    };
    let source = case("constructors_fill_in_the_settings_defaults");
    let scene = load_in(&source, "test", 48000, None, None, &config).unwrap();
    let instrument = &scene.timeline.instruments[0];
    assert_eq!(instrument.wave().frame(0).len(), 512);
    assert_eq!(instrument.wave().slopes[0].len(), 65);
    assert_eq!(instrument.attack().curve.len(), 65);
    assert_eq!(
        instrument.wave().position_mod.as_ref().unwrap().cycle.len(),
        512
    );
    assert_eq!(
        instrument.steal_glide(),
        std::time::Duration::from_millis(9)
    );
    let filter = scene.filter.as_ref().unwrap();
    assert_eq!(filter.glide, std::time::Duration::from_millis(20));
}
