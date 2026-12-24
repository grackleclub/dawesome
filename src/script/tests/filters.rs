use super::*;

// a scene whose one effect is `<expr>`, or with none for ""
fn with_filter(filter: &str) -> Result<Scene, Error> {
    let field = if filter.is_empty() {
        String::new()
    } else {
        format!("effects = {{ {filter} }},")
    };
    let source = format!(
        r#"
        local filter = daw.filter
        return daw.scene({{ {field} }})
        "#
    );
    load_source(&source, "test", 48000)
}

#[test]
fn no_filter_means_none() {
    assert_eq!(with_filter("").unwrap().filter(), None);
}

#[test]
fn lowpass_reads_into_filter() {
    let scene = with_filter("filter.lowpass({ cutoff = 800 })").unwrap();
    assert_eq!(
        scene.filter().cloned(),
        Some(crate::spec::Filter {
            kind: crate::spec::Kind::Lowpass,
            cutoff: 800.0,
            damping: std::f32::consts::SQRT_2,
            root: 1.0,
            cutoff_mod: None,
            glide: std::time::Duration::from_millis(5),
        })
    );
}

#[test]
fn cutoff_mod_bakes_an_lfo_in_its_unit() {
    for (depth, unit) in [
        ("depth_hz = 300", crate::spec::Unit::Hz),
        ("depth_octaves = 1.5", crate::spec::Unit::Octaves),
    ] {
        let lfo = format!("daw.lfo({{ rate = 0.5, {depth} }})");
        let scene = with_filter(&format!(
            "filter.lowpass({{ cutoff = 800, cutoff_mod = {lfo} }})"
        ))
        .unwrap();
        assert!(scene.clean());
        let sweep = scene.filter().cloned().unwrap().cutoff_mod.unwrap();
        assert_eq!(sweep.unit, unit);
        assert_eq!(sweep.lfo.rate, 0.5);
        assert!(
            [300.0, 1.5].contains(&sweep.lfo.depth),
            "{}",
            sweep.lfo.depth
        );
        assert_eq!(rising_zero(&sweep.lfo.cycle), Some(0));
    }
}

#[test]
fn bell_gain_converts_from_db() {
    let scene = with_filter("filter.bell({ cutoff = 1000, gain = 6 })").unwrap();
    let root = scene.filter().cloned().unwrap().root;
    assert!((root - 10f32.powf(6.0 / 80.0)).abs() < 1e-4, "root {root}");
}

#[test]
fn full_resonance_reaches_min_damping() {
    let scene = with_filter("filter.lowpass({ cutoff = 800, resonance = 1 })").unwrap();
    assert_eq!(
        scene.filter().cloned().unwrap().damping,
        crate::spec::MIN_DAMPING
    );
}

#[test]
fn filter_in_sequence_file() {
    let scene = load_source(&case("filter_in_sequence_file"), "test", 48000).unwrap();
    assert_eq!(
        scene.filter().cloned().unwrap().kind,
        crate::spec::Kind::Highpass
    );
}

#[test]
fn filter_report_keeps_written_values() {
    let scene = with_filter("filter.bell({ cutoff = 1000, resonance = 0.5, gain = 6 })").unwrap();
    let report = scene.filter_report().unwrap();
    assert_eq!(report.kind, "bell");
    assert_eq!(report.cutoff, 1000.0);
    assert_eq!(report.resonance, Some(0.5));
    assert_eq!(report.gain, Some(6.0));
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    assert!(scene.clean());
}

#[test]
fn shelf_report_has_no_resonance() {
    let scene = with_filter("filter.low_shelf({ cutoff = 200, gain = -3 })").unwrap();
    let report = scene.filter_report().unwrap();
    assert_eq!(report.resonance, None);
    assert_eq!(report.gain, Some(-3.0));
}

#[test]
fn cutoff_above_ceiling_warns() {
    // the ceiling at 48 kHz is 0.49 × 48000 = 23520 Hz
    let scene = with_filter("filter.lowpass({ cutoff = 30000 })").unwrap();
    let warnings = &scene.filter_report().unwrap().diagnostics;
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        matches!(
            warnings[0].kind,
            DiagnosticKind::CutoffAbove {
                cutoff: 30000.0,
                ceiling,
                sample_rate: 48000,
            } if ceiling.round() == 23520.0
        ),
        "{:?}",
        warnings[0]
    );
    assert!(!scene.clean());
}

#[test]
fn cutoff_below_floor_warns() {
    let scene = with_filter("filter.highpass({ cutoff = 5 })").unwrap();
    let warnings = &scene.filter_report().unwrap().diagnostics;
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(!scene.clean());
}

#[test]
fn the_cutoff_ceiling_is_exact() {
    let scene = load_source(
        "return daw.scene({ effects = { daw.filter.lowpass({ cutoff = 90000 }) } })",
        "scene.lua",
        48000,
    )
    .unwrap();
    let report = scene.filter_report().expect("a filter");
    assert!(matches!(
        report.diagnostics[0].kind,
        crate::spec::DiagnosticKind::CutoffAbove { ceiling, .. } if ceiling == 23520.0
    ));
}
