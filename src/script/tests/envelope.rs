use super::*;

// A stage's levels, sample by sample, as render reads them: stretched to
// its length at `rate` and scaled from `from` to `to`.
fn levels(stage: &crate::spec::Segment, rate: f64, from: f32, to: f32) -> Vec<f32> {
    let len = stage.samples(rate);
    (0..len)
        .map(|i| from + (to - from) * stage.along(i, len))
        .collect()
}

// The slopes are Lua, so they are exercised through a real bake. Rate
// 1000 makes milliseconds map 1:1 to samples, so ms is the step count.
// attack rises 0 -> 1, release falls sustain -> 0.
fn baked(ctor: &str, ms: u32) -> (Vec<f32>, Vec<f32>) {
    let source = format!(
        r#"
        local slope = daw.slope
        local a = daw.instrument({{
            oscillator = daw.osc({{ waveforms = {{ daw.wave.triangle }} }}),
            envelope = daw.envelope({{
                attack = {ms},
                attack_curve = {ctor},
                sustain = 1,
                release = {ms},
                release_curve = {ctor},
            }}),
        }})
        return daw.scene({{
            play = {{ daw.sequence({{ steps = {{ a:note(60) }} }}) }},
        }})
        "#
    );
    let scene = load_fixed(&source, "test", 1000).unwrap();
    let instrument = &scene.timeline.instruments[0];
    (
        levels(instrument.attack(), 1000.0, 0.0, 1.0),
        levels(instrument.release(), 1000.0, 1.0, 0.0),
    )
}

#[test]
fn an_exponential_slope_starts_at_initial_and_curves() {
    let (attack, _) = baked("slope.exponential(3)", 8);

    assert_eq!(attack.len(), 8);
    assert_eq!(attack[0], 0.0, "starts exactly at initial, like linear");

    // hand-checked against (1 - e^-3t) / (1 - e^-3)
    for (index, expected) in [(1, 0.329), (2, 0.555), (4, 0.818), (7, 0.976)] {
        assert!(
            (attack[index] - expected).abs() < 1e-3,
            "attack[{index}] = {} want {expected}",
            attack[index]
        );
    }

    // curved, not straight: linear puts the midpoint at 0.5
    let (linear, _) = baked("slope.linear", 8);
    assert!(attack[4] > linear[4] + 0.2);
}

#[test]
fn an_exponential_slope_runs_in_both_directions() {
    let (_, release) = baked("slope.exponential(3)", 8);

    assert_eq!(release[0], 1.0);
    for pair in release.windows(2) {
        assert!(
            pair[1] < pair[0],
            "a falling segment must decrease: {release:?}"
        );
    }
    // the classic quick drop and long tail: past halfway in one eighth
    assert!(release[1] < 0.7);
}

#[test]
fn any_function_of_t_is_a_curve() {
    let (attack, release) = baked("function(t) return t * t end", 4);
    assert_eq!(attack, [0.0, 0.0625, 0.25, 0.5625]);
    // the same shape, scaled to fall from sustain (1) to 0
    assert_eq!(release, [1.0, 0.9375, 0.75, 0.4375]);
}

#[test]
fn a_curve_outside_0_to_1_is_clamped_and_named() {
    let scene = load_fixed(
        &case("a_curve_outside_0_to_1_is_clamped_and_named"),
        "test",
        1000,
    )
    .unwrap();
    let curve = &scene.timeline.instruments[0].attack().curve;
    assert!(curve.iter().all(|&along| along == 1.0), "{curve:?}");
    let report = &scene.reports[0].1;
    assert!(
        report.diagnostics.iter().any(|d| d.kind
            == DiagnosticKind::CurveClamped {
                field: "attack_curve",
                points: CURVE_POINTS + 1,
            }),
        "{:?}",
        report.diagnostics
    );
    assert!(!scene.clean());
}

#[test]
fn a_zero_length_slope_is_empty() {
    assert!(baked("slope.exponential(3)", 0).0.is_empty());
    assert!(baked("slope.linear", 0).0.is_empty());
}

#[test]
fn bakes_the_triangle_landmarks() {
    let scene = one_instrument(10, 48000);
    let table = &scene.timeline.instruments[0].wave();
    // one waveform is a table of one frame, until wavetables add more
    assert_eq!(table.frame_count(), 1);
    let wave = table.frame(0);
    assert_eq!(wave.len(), TABLE_SIZE);

    let quarter = TABLE_SIZE / 4;
    for (index, expected) in [
        (0, 0.0),
        (quarter, 1.0),
        (2 * quarter, 0.0),
        (3 * quarter, -1.0),
    ] {
        assert!(
            (wave[index] - expected).abs() < 1e-4,
            "wave[{index}] = {} want {expected}",
            wave[index]
        );
    }
}

// stretching reads between baked points, so a long stage at a high rate
// must still match the curve itself, sample by sample
#[test]
fn a_stretched_curve_matches_the_curve() {
    let rate = 96000.0;
    let scene = load_fixed(
        &case("a_stretched_curve_matches_the_curve"),
        "test",
        rate as u32,
    )
    .unwrap();
    let attack = levels(scene.timeline.instruments[0].attack(), rate, 0.0, 1.0);
    assert_eq!(attack.len(), 192_000);
    let exact = |t: f64| (1.0 - (-3.0 * t).exp()) / (1.0 - (-3.0f64).exp());
    for (i, &level) in attack.iter().enumerate() {
        let want = exact(i as f64 / attack.len() as f64);
        assert!(
            (f64::from(level) - want).abs() < 1e-5,
            "attack[{i}] = {level} want {want}"
        );
    }
}

#[test]
fn a_curve_is_baked_once_whatever_its_length_or_rate() {
    let short = one_instrument(10, 48000);
    let long = one_instrument(2000, 96000);
    let (short, long) = (
        &short.timeline.instruments[0].attack(),
        &long.timeline.instruments[0].attack(),
    );
    assert_eq!(short.curve.len(), CURVE_POINTS + 1);
    assert_eq!(short.curve, long.curve);

    // the length is stretched to at playback
    assert_eq!(short.samples(48000.0), 480);
    assert_eq!(short.samples(44100.0), 441);
    assert_eq!(long.samples(96000.0), 192_000);
}
