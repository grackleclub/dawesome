use super::*;

fn wave_from(f: impl Fn(f32) -> f32, points: usize) -> Vec<f32> {
    (0..points)
        .map(|i| f(i as f32 / points as f32).clamp(-1.0, 1.0))
        .collect()
}

fn triangle(phase: f32) -> f32 {
    if phase < 0.25 {
        4.0 * phase
    } else if phase < 0.75 {
        2.0 - 4.0 * phase
    } else {
        4.0 * phase - 4.0
    }
}

/// A linear stage `ms` long; at the 1000 Hz rate inspect is given
/// below, one sample per ms.
fn segment(ms: f64) -> crate::spec::Segment {
    crate::spec::Segment {
        curve: vec![0.0, 1.0],
        ms,
    }
}

fn instrument_with(wave: Vec<f32>) -> Instrument {
    released_after(wave, 2.0)
}

fn released_after(wave: Vec<f32>, release_ms: f64) -> Instrument {
    Instrument::new(
        wave.into(),
        segment(2.0),
        segment(1.0),
        0.7,
        segment(release_ms),
        1,
        std::time::Duration::from_millis(5),
    )
    .unwrap()
}

#[test]
fn clean_triangle_raises_nothing() {
    let report = inspect(&instrument_with(wave_from(triangle, 2048)), 1000, &[0], &[]);
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    assert_eq!(report.peak, 1.0);
    assert!(report.dc.abs() < 1e-6);
}

#[test]
fn flags_clamping() {
    let report = inspect(
        &instrument_with(wave_from(triangle, 2048)),
        1000,
        &[17],
        &[],
    );
    assert!(report.diagnostics.iter().any(|d| d.kind
        == DiagnosticKind::WaveClamped {
            wave: None,
            points: 17
        }));
}

#[test]
fn flags_dc_offset() {
    // a triangle lifted entirely above zero
    let report = inspect(
        &instrument_with(wave_from(|p| triangle(p) * 0.4 + 0.5, 2048)),
        1000,
        &[0],
        &[],
    );
    assert!(report
        .diagnostics
        .iter()
        .any(|d| matches!(d.kind, DiagnosticKind::DcOffset { .. })));
}

#[test]
fn flags_wrap_discontinuity() {
    // a saw ends at +1 and restarts at -1: a step of 2.0 every cycle
    let report = inspect(
        &instrument_with(wave_from(|p| 2.0 * p - 1.0, 2048)),
        1000,
        &[0],
        &[],
    );
    assert!(report
        .diagnostics
        .iter()
        .any(|d| matches!(d.kind, DiagnosticKind::Seam { .. })));
}

#[test]
fn a_jump_the_shape_already_makes_is_not_flagged_at_the_wrap() {
    // a square jumps mid-cycle as well as at the wrap, so the wrap is no
    // rougher than the shape
    let report = inspect(
        &instrument_with(wave_from(|p| if p < 0.5 { 1.0 } else { -1.0 }, 2048)),
        1000,
        &[0],
        &[],
    );
    assert!(!report
        .diagnostics
        .iter()
        .any(|d| matches!(d.kind, DiagnosticKind::Seam { .. })));
}

#[test]
fn flags_a_wave_that_never_rises_through_zero() {
    let report = inspect(
        &instrument_with(wave_from(|p| triangle(p) * 0.4 + 0.5, 2048)),
        1000,
        &[0],
        &[],
    );
    assert!(report
        .diagnostics
        .iter()
        .any(|d| d.kind == DiagnosticKind::NoRisingZero { wave: None }));
}

#[test]
fn a_cycle_starts_at_its_first_rise_through_zero() {
    // a saw reaches 0 exactly, halfway
    let saw = [-1.0, -0.75, -0.5, -0.25, 0.0, 0.25, 0.5, 0.75];
    assert_eq!(rising_zero(&saw), Some(4));
    // a square never touches 0, so the first positive point after the
    // crossing counts
    assert_eq!(rising_zero(&[-1.0, -1.0, 1.0, 1.0]), Some(2));
    // the point before the first is the last, since a cycle wraps
    assert_eq!(rising_zero(&[1.0, 1.0, -1.0, -1.0]), Some(0));
    assert_eq!(rising_zero(&[0.5, 0.25, 0.5, 0.75]), None);
}

#[test]
fn a_saw_bakes_starting_from_zero_rising() {
    let scene = load_source(
        &case("a_saw_bakes_starting_from_zero_rising"),
        "test",
        48000,
    )
    .unwrap();
    let wave = scene.timeline.instruments[0].wave().frame(0);
    assert_eq!(wave[0], 0.0);
    assert!(wave[1] > 0.0);
    assert!(wave[wave.len() - 1] < 0.0);
}

#[test]
fn flags_weak_peak() {
    let report = inspect(
        &instrument_with(wave_from(|p| triangle(p) * 0.2, 2048)),
        1000,
        &[0],
        &[],
    );
    assert!(report
        .diagnostics
        .iter()
        .any(|d| matches!(d.kind, DiagnosticKind::LowPeak { wave: None, .. })));
}

#[test]
fn flags_zero_release() {
    // sustain outside 0..1 is no longer a warning here: schema::ENVELOPE
    // rejects it before anything is baked
    let instrument = released_after(wave_from(triangle, 2048), 0.0);
    let report = inspect(&instrument, 1000, &[0], &[]);
    assert!(report
        .diagnostics
        .iter()
        .any(|d| d.kind == DiagnosticKind::ReleaseZero));
}
