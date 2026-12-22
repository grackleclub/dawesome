use super::*;

fn sine(hz: f32, sample_rate: f32, len: usize) -> Vec<f32> {
    (0..len)
        .map(|i| (std::f32::consts::TAU * hz * i as f32 / sample_rate).sin())
        .collect()
}

#[test]
fn a_sine_at_440_reads_a4() {
    let wave = sine(440.0, 48_000.0, 4096);
    let hz = detect(&wave, 48_000.0, &mut Vec::new()).unwrap();
    assert!((hz - 440.0).abs() < 1.0);
    let reading = name(hz);
    assert_eq!(reading.note, "A");
    assert_eq!(reading.octave, 4);
    assert_eq!(reading.cents, 0);
}

#[test]
fn twenty_cents_sharp_reads_as_such() {
    let reading = name(440.0 * 2f32.powf(20.0 / 1200.0));
    assert_eq!(reading.note, "A");
    assert_eq!(reading.octave, 4);
    assert_eq!(reading.cents, 20);
}

#[test]
fn flat_of_a_note_rounds_to_the_nearest() {
    // 12 cents under C#3
    let reading = name(138.59 * 2f32.powf(-12.0 / 1200.0));
    assert_eq!(reading.note, "C#");
    assert_eq!(reading.octave, 3);
    assert_eq!(reading.cents, -12);
}

#[test]
fn a_reading_displays_as_note_octave_and_signed_cents() {
    let a4 = Reading {
        note: "A",
        octave: 4,
        cents: 0,
    };
    let c3 = Reading {
        note: "C#",
        octave: 3,
        cents: -12,
    };
    assert_eq!(a4.to_string(), "A4+0");
    assert_eq!(c3.to_string(), "C#3-12");
}

#[test]
fn the_fundamental_wins_over_its_harmonics() {
    let low = sine(110.0, 48_000.0, 4096);
    let high = sine(220.0, 48_000.0, 4096);
    let wave: Vec<f32> = low.iter().zip(&high).map(|(a, b)| a + 0.8 * b).collect();
    let hz = detect(&wave, 48_000.0, &mut Vec::new()).unwrap();
    assert!((hz - 110.0).abs() < 1.0);
}

#[test]
fn silence_has_no_pitch() {
    assert_eq!(detect(&[0.0; 4096], 48_000.0, &mut Vec::new()), None);
}

#[test]
fn quiet_below_the_floor_has_no_pitch() {
    let wave: Vec<f32> = sine(440.0, 48_000.0, 4096)
        .iter()
        .map(|s| s * 1e-4)
        .collect();
    assert_eq!(detect(&wave, 48_000.0, &mut Vec::new()), None);
}

#[test]
fn noise_has_no_pitch() {
    let mut state = 12345u32;
    let wave: Vec<f32> = (0..4096)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / (1u32 << 23) as f32 - 1.0
        })
        .collect();
    assert_eq!(detect(&wave, 48_000.0, &mut Vec::new()), None);
}

#[test]
fn non_finite_samples_have_no_pitch() {
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut wave = sine(440.0, 48_000.0, 4096);
        wave[4000] = bad;
        assert_eq!(detect(&wave, 48_000.0, &mut Vec::new()), None);
    }
}

#[test]
fn too_short_a_window_has_no_pitch() {
    assert_eq!(detect(&[0.5; 10], 48_000.0, &mut Vec::new()), None);
    assert_eq!(detect(&[], 48_000.0, &mut Vec::new()), None);
}

#[test]
fn the_edges_of_the_range_read() {
    for hz in [40.0, 2000.0] {
        let wave = sine(hz, 48_000.0, 4096);
        let got = detect(&wave, 48_000.0, &mut Vec::new()).unwrap();
        assert!((got - hz).abs() < hz * 0.01, "{hz} read {got}");
    }
}

#[test]
fn the_score_buffer_is_reused() {
    let wave = sine(440.0, 48_000.0, 4096);
    let mut scores = Vec::new();
    detect(&wave, 48_000.0, &mut scores).unwrap();
    assert!(!scores.is_empty());
    let at = scores.as_ptr();
    detect(&wave, 48_000.0, &mut scores).unwrap();
    assert_eq!(scores.as_ptr(), at);
}

/// The squared correlation at `lag`, summed directly: what `detect`'s
/// running sums and lanes must agree with.
fn brute(window: &[f32], lag: usize) -> f32 {
    let (head, tail) = (&window[..window.len() - lag], &window[lag..]);
    let (mut cross, mut first, mut second) = (0.0, 0.0, 0.0);
    for (a, b) in head.iter().zip(tail) {
        cross += a * b;
        first += a * a;
        second += b * b;
    }
    if cross <= 0.0 {
        return 0.0;
    }
    cross * cross / (first * second)
}

#[test]
fn every_score_matches_the_direct_sum() {
    let rate = 48_000.0;
    let low = sine(110.0, rate, 4096);
    let high = sine(1234.5, rate, 4096);
    let mixed: Vec<f32> = low.iter().zip(&high).map(|(a, b)| a + 0.3 * b).collect();
    // a window of odd length, so the lanes leave a remainder
    for wave in [sine(440.0, rate, 4096), mixed, sine(97.0, rate, 3001)] {
        let mut scores = Vec::new();
        detect(&wave, rate, &mut scores).unwrap();
        let shortest = (rate / HIGH_HZ).ceil() as usize - 1;
        assert_eq!(scores.len(), (rate / LOW_HZ) as usize + 2 - shortest);
        for (at, &got) in scores.iter().enumerate() {
            let want = brute(&wave, shortest + at);
            assert!(
                (got - want).abs() < 1e-4,
                "lag {}: {got} {want}",
                shortest + at
            );
        }
    }
}
