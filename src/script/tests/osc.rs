use super::*;

#[test]
fn constructed_values_share_no_default() {
    load_source(&case("constructed_values_share_no_default"), "test", 48000).unwrap();
}

#[test]
fn an_osc_table_bakes_one_frame_per_wave_each_rising_from_zero() {
    let scene = load_source(
        &case("an_osc_table_bakes_one_frame_per_wave_each_rising_from_zero"),
        "scene.lua",
        48000,
    )
    .unwrap();
    let wave = &scene.timeline.instruments[0].wave();
    assert_eq!(wave.frame_count(), 3);
    assert_eq!(scene.reports[0].1.frames, 3);
    for k in 0..3 {
        assert_eq!(rising_zero(wave.frame(k)), Some(0), "frame {k}");
    }
    assert!(scene.clean(), "{:?}", scene.reports[0].1.diagnostics);
}

#[test]
fn one_waveform_warns_that_slopes_and_position_do_nothing() {
    let scene = load_source(
        &case("one_waveform_warns_that_slopes_and_position_do_nothing"),
        "scene.lua",
        48000,
    )
    .unwrap();
    let wave = &scene.timeline.instruments[0].wave();
    assert_eq!(wave.frame_count(), 1);
    assert_eq!(wave.blend(), (0, 0, 0.0));
    let unused: Vec<&DiagnosticKind> = scene.reports[0]
        .1
        .diagnostics
        .iter()
        .map(|d| &d.kind)
        .filter(|kind| matches!(kind, DiagnosticKind::OneWaveform { .. }))
        .collect();
    assert_eq!(
        unused,
        [
            &DiagnosticKind::OneWaveform { field: "slopes" },
            &DiagnosticKind::OneWaveform { field: "position" },
        ]
    );
}

#[test]
fn a_position_mod_bakes_an_lfo_that_starts_from_rest() {
    let scene = load_source(
        &case("a_position_mod_bakes_an_lfo_that_starts_from_rest"),
        "scene.lua",
        48000,
    )
    .unwrap();
    let lfo = scene.timeline.instruments[0]
        .wave()
        .position_mod
        .as_ref()
        .unwrap();
    assert_eq!((lfo.rate, lfo.depth), (0.5, 0.3));
    assert_eq!(rising_zero(&lfo.cycle), Some(0));
    assert!(scene.clean(), "{:?}", scene.reports[0].1.diagnostics);
}

#[test]
fn one_waveform_bakes_no_lfo_and_warns_about_position_mod() {
    let scene = load_source(
        &case("one_waveform_bakes_no_lfo_and_warns_about_position_mod"),
        "scene.lua",
        48000,
    )
    .unwrap();
    assert!(scene.timeline.instruments[0].wave().position_mod.is_none());
    assert!(scene.reports[0].1.diagnostics.iter().any(|d| d.kind
        == DiagnosticKind::OneWaveform {
            field: "position_mod"
        }));
}

#[test]
fn osc_fills_position_mod_depth_on_a_copy() {
    let scene = load_source(
        &case("osc_fills_position_mod_depth_on_a_copy"),
        "scene.lua",
        48000,
    )
    .unwrap();
    let lfo = scene.timeline.instruments[0]
        .wave()
        .position_mod
        .as_ref()
        .unwrap();
    assert_eq!(lfo.depth, settings().defaults.position_mod_depth as f32);
}

#[test]
fn the_stock_sweep_instrument_loads_clean() {
    let source = case("the_stock_sweep_instrument_loads_clean");
    let scene = load_source(&source, "scene.lua", 48000).unwrap();
    assert!(scene.clean(), "{:?}", scene.reports[0].1.diagnostics);
}

#[test]
fn morph_starts_on_its_first_waveform() {
    let source = case("morph_starts_on_its_first_waveform");
    let scene = load_source(&source, "scene.lua", 48000).unwrap();
    assert!(scene.clean(), "{:?}", scene.reports[0].1.diagnostics);
    let wave = scene.timeline.instruments[0].wave();
    let lfo = wave.position_mod.as_ref().unwrap();
    assert_eq!(wave.position + lfo.depth * lfo.cycle[0], 0.0);
}
