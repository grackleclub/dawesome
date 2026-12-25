use super::*;

const DETECT: Detect = Detect {
    low: 40.0,
    high: 2000.0,
    window: 0.085,
    clarity: 0.5,
    harmonic: 0.9,
    floor: 1e-6,
};

/// Twelve-tone equal temperament from A440.
fn equal() -> Vec<f32> {
    (0..128)
        .map(|note| 440.0 * 2f32.powf((note as f32 - 69.0) / 12.0))
        .collect()
}

fn near(got: f32, want: f32) -> bool {
    (got - want).abs() < 0.01
}

fn sine(hz: f32, sample_rate: f32, len: usize) -> Vec<f32> {
    (0..len)
        .map(|i| (std::f32::consts::TAU * hz * i as f32 / sample_rate).sin())
        .collect()
}

#[test]
fn a_sine_at_440_reads_a4() {
    let wave = sine(440.0, 48_000.0, 4096);
    let hz = detect(&wave, 48_000.0, DETECT, &mut Vec::new()).unwrap();
    assert!((hz - 440.0).abs() < 1.0);
    let reading = nearest(hz, &equal()).unwrap();
    assert_eq!(reading.note, 69);
    assert!(reading.cents.abs() < 0.1, "{}", reading.cents);
}

#[test]
fn twenty_cents_sharp_reads_as_such() {
    let reading = nearest(440.0 * 2f32.powf(20.0 / 1200.0), &equal()).unwrap();
    assert_eq!(reading.note, 69);
    assert!(near(reading.cents, 20.0), "{}", reading.cents);
}

#[test]
fn flat_of_a_note_reads_against_the_nearest() {
    // 12 cents under C#3
    let c3 = equal()[49];
    let reading = nearest(c3 * 2f32.powf(-12.0 / 1200.0), &equal()).unwrap();
    assert_eq!(reading.note, 49);
    assert!(near(reading.cents, -12.0), "{}", reading.cents);
}

#[test]
fn a_tenth_of_a_cent_reads() {
    let reading = nearest(440.0 * 2f32.powf(0.1 / 1200.0), &equal()).unwrap();
    assert!(near(reading.cents, 0.1), "{}", reading.cents);
}

#[test]
fn a_just_third_reads_exact_in_a_just_tuning() {
    // C4 to E4 at 5/4: 14 cents under equal temperament's
    let mut just = equal();
    let e4 = just[60] * 5.0 / 4.0;
    just[64] = e4;
    let reading = nearest(e4, &just).unwrap();
    assert_eq!(reading.note, 64);
    assert!(near(reading.cents, 0.0), "{}", reading.cents);
    let equal = nearest(e4, &equal()).unwrap();
    assert!(near(equal.cents, -13.69), "{}", equal.cents);
}

#[test]
fn no_tuning_reads_nothing() {
    assert_eq!(nearest(440.0, &[]), None);
}

#[test]
fn the_fundamental_wins_over_its_harmonics() {
    let low = sine(110.0, 48_000.0, 4096);
    let high = sine(220.0, 48_000.0, 4096);
    let wave: Vec<f32> = low.iter().zip(&high).map(|(a, b)| a + 0.8 * b).collect();
    let hz = detect(&wave, 48_000.0, DETECT, &mut Vec::new()).unwrap();
    assert!((hz - 110.0).abs() < 1.0);
}

#[test]
fn silence_has_no_pitch() {
    assert_eq!(
        detect(&[0.0; 4096], 48_000.0, DETECT, &mut Vec::new()),
        None
    );
}

#[test]
fn quiet_below_the_floor_has_no_pitch() {
    let wave: Vec<f32> = sine(440.0, 48_000.0, 4096)
        .iter()
        .map(|s| s * 1e-4)
        .collect();
    assert_eq!(detect(&wave, 48_000.0, DETECT, &mut Vec::new()), None);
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
    assert_eq!(detect(&wave, 48_000.0, DETECT, &mut Vec::new()), None);
}

#[test]
fn non_finite_samples_have_no_pitch() {
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut wave = sine(440.0, 48_000.0, 4096);
        wave[4000] = bad;
        assert_eq!(detect(&wave, 48_000.0, DETECT, &mut Vec::new()), None);
    }
}

#[test]
fn too_short_a_window_has_no_pitch() {
    assert_eq!(detect(&[0.5; 10], 48_000.0, DETECT, &mut Vec::new()), None);
    assert_eq!(detect(&[], 48_000.0, DETECT, &mut Vec::new()), None);
}

#[test]
fn the_edges_of_the_range_read() {
    for hz in [40.0, 2000.0] {
        let wave = sine(hz, 48_000.0, 4096);
        let got = detect(&wave, 48_000.0, DETECT, &mut Vec::new()).unwrap();
        assert!((got - hz).abs() < hz * 0.01, "{hz} read {got}");
    }
}

#[test]
fn the_score_buffer_is_reused() {
    let wave = sine(440.0, 48_000.0, 4096);
    let mut scores = Vec::new();
    detect(&wave, 48_000.0, DETECT, &mut scores).unwrap();
    assert!(!scores.is_empty());
    let at = scores.as_ptr();
    detect(&wave, 48_000.0, DETECT, &mut scores).unwrap();
    assert_eq!(scores.as_ptr(), at);
}

/// Summed directly: what `detect`'s running sums and lanes must agree with.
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
    // odd length, so the lanes leave a remainder
    for wave in [sine(440.0, rate, 4096), mixed, sine(97.0, rate, 3001)] {
        let mut scores = Vec::new();
        detect(&wave, rate, DETECT, &mut scores).unwrap();
        let shortest = (rate / DETECT.high).ceil() as usize - 1;
        assert_eq!(scores.len(), (rate / DETECT.low) as usize + 2 - shortest);
        let read = &wave[wave.len().saturating_sub(window(rate, &DETECT))..];
        for (at, &got) in scores.iter().enumerate() {
            let want = brute(read, shortest + at);
            assert!(
                (got - want).abs() < 1e-4,
                "lag {}: {got} {want}",
                shortest + at
            );
        }
    }
}

#[test]
fn a_five_string_basss_low_b_reads_with_the_range_down_to_25_hz() {
    let b0 = 30.87;
    let wide = Detect {
        low: 25.0,
        ..DETECT
    };
    for rate in [44_100.0, 48_000.0, 96_000.0] {
        let wave = sine(b0, rate, window(rate, &wide));
        let got = detect(&wave, rate, wide, &mut Vec::new()).unwrap();
        assert!((got - b0).abs() < b0 * 0.01, "{rate}: read {got}");
        // B0, MIDI 23
        assert_eq!(nearest(got, &equal()).unwrap().note, 23, "{rate}");
        // a floor of 40 hz misses it
        let missed = detect(&wave, rate, DETECT, &mut Vec::new());
        assert!(
            missed.is_none_or(|hz| (hz - b0).abs() > 1.0),
            "{rate}: {missed:?}"
        );
    }
}

#[test]
fn the_window_grows_only_when_the_low_bound_needs_it() {
    let wide = Detect {
        low: 25.0,
        ..DETECT
    };
    // 85 ms
    assert_eq!(window(48_000.0, &DETECT), 4080);
    assert_eq!(window(48_000.0, &wide), 4080);
    let short = Detect {
        window: 0.05,
        ..wide
    };
    // two periods of 25 hz at 96 khz do not fit 50 ms
    assert_eq!(window(96_000.0, &short), 2 * 3840 + 4);
}

#[test]
fn the_lowest_bound_at_a_high_rate_costs_no_more_than_the_cap() {
    let range = Detect {
        low: 10.0,
        high: 5000.0,
        window: 0.01,
        ..DETECT
    };
    let rate = 192_000.0;
    assert_eq!(window(rate, &range), 2 * 4096 + 4);
    // a period of 9600 samples, past the longest lag read
    let wave = sine(20.0, rate, window(rate, &range));
    let mut scores = Vec::new();
    assert_eq!(detect(&wave, rate, range, &mut scores), None);
    assert!(scores.len() <= 4096, "{}", scores.len());
    // within the cap it still reads
    let wave = sine(50.0, rate, window(rate, &range));
    let got = detect(&wave, rate, range, &mut scores).unwrap();
    assert!((got - 50.0).abs() < 0.5, "{got}");
}
