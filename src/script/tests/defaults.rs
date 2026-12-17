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
}
