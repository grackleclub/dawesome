use super::*;

fn stage(curve: Vec<f32>) -> Segment {
    Segment { curve, ms: 1.0 }
}

fn build(wave: Wavetable, attack: Vec<f32>) -> Result<Instrument, InstrumentError> {
    Instrument::new(
        wave,
        stage(attack),
        stage(vec![0.0, 1.0]),
        0.5,
        stage(vec![0.0, 1.0]),
        1,
        std::time::Duration::from_millis(5),
    )
}

fn table(frames: Vec<f32>, points: usize) -> Wavetable {
    Wavetable {
        frames,
        points,
        slopes: Vec::new(),
        position: 0.0,
        position_mod: None,
    }
}

#[test]
fn a_clean_instrument_builds() {
    assert!(build(vec![0.0, 1.0, 0.0, -1.0].into(), vec![0.0, 1.0]).is_ok());
}

#[test]
fn an_empty_wave_is_refused() {
    let err = build(Vec::new().into(), vec![0.0, 1.0]).err();
    assert_eq!(err, Some(InstrumentError::NoFrames));
    let err = build(table(Vec::new(), 4), vec![0.0, 1.0]).err();
    assert_eq!(err, Some(InstrumentError::NoFrames));
}

#[test]
fn every_frame_is_checked() {
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1.5, -1.01] {
        let wave = table(vec![0.0, 1.0, 0.0, -1.0, 0.0, 1.0, bad, -1.0], 4);
        let err = build(wave, vec![0.0, 1.0]).err().expect("refused");
        let InstrumentError::Wave { frame, phase, .. } = err else {
            panic!("{err:?}");
        };
        assert_eq!((frame, phase), (1, 0.5), "for {bad}");
    }
}

fn swept(slopes: Vec<Vec<f32>>, position: f32, cycle: Vec<f32>) -> Wavetable {
    Wavetable {
        slopes,
        position,
        position_mod: Some(Lfo {
            cycle,
            rate: 1.0,
            depth: 0.5,
        }),
        ..table(vec![0.0, 1.0, 0.0, -1.0], 2)
    }
}

#[test]
fn slopes_position_and_lfo_are_checked() {
    let ok = || swept(vec![vec![0.0, 1.0]], 0.5, vec![0.0, 1.0]);
    assert!(build(ok(), vec![0.0, 1.0]).is_ok());
    for bad in [f32::NAN, f32::INFINITY, 1.5, -0.5] {
        let err = build(
            swept(vec![vec![0.0, 1.0], vec![0.0, bad, 1.0]], 0.5, vec![0.0]),
            vec![0.0, 1.0],
        )
        .err();
        assert!(
            matches!(err, Some(InstrumentError::Slope { index: 1, t, .. }) if t == 0.5),
            "{err:?}"
        );
        let err = build(swept(vec![], bad, vec![0.0]), vec![0.0, 1.0]).err();
        assert!(
            matches!(err, Some(InstrumentError::Position { .. })),
            "{err:?}"
        );
    }
    for bad in [f32::NAN, f32::NEG_INFINITY, 1.5] {
        let err = build(swept(vec![], 0.5, vec![0.0, bad]), vec![0.0, 1.0]).err();
        assert!(
            matches!(err, Some(InstrumentError::Lfo { phase, .. }) if phase == 0.5),
            "{err:?}"
        );
    }
}

fn lfo(rate: f32, depth: f32) -> Wavetable {
    Wavetable {
        position_mod: Some(Lfo {
            cycle: vec![0.0, 1.0],
            rate,
            depth,
        }),
        ..table(vec![0.0, 1.0, 0.0, -1.0], 2)
    }
}

#[test]
fn lfo_rate_and_depth_are_checked() {
    assert!(build(lfo(0.0, 0.0), vec![0.0, 1.0]).is_ok());
    assert!(build(lfo(20.0, 1.0), vec![0.0, 1.0]).is_ok());
    for bad in [f32::NAN, f32::INFINITY, -0.1] {
        let err = build(lfo(bad, 0.5), vec![0.0, 1.0]).err();
        assert!(
            matches!(err, Some(InstrumentError::LfoRate { .. })),
            "{err:?} for {bad}"
        );
    }
    for bad in [f32::NAN, f32::INFINITY, -0.1, 1.5] {
        let err = build(lfo(1.0, bad), vec![0.0, 1.0]).err();
        assert!(
            matches!(err, Some(InstrumentError::LfoDepth { .. })),
            "{err:?} for {bad}"
        );
    }
}

#[test]
fn every_time_is_checked() {
    let timed = |ms: [f64; 3]| {
        let segment = |ms| Segment {
            curve: vec![0.0, 1.0],
            ms,
        };
        Instrument::new(
            vec![0.0, 1.0].into(),
            segment(ms[0]),
            segment(ms[1]),
            0.5,
            segment(ms[2]),
            1,
            std::time::Duration::from_millis(5),
        )
    };
    assert!(timed([0.0, 0.0, 0.0]).is_ok());
    for bad in [f64::NAN, f64::INFINITY, -1.0] {
        let err = timed([1.0, 1.0, bad]).err();
        assert!(
            matches!(
                err,
                Some(InstrumentError::Time {
                    stage: "release",
                    ..
                })
            ),
            "{err:?} for {bad}"
        );
    }
}

#[test]
fn no_voices_is_refused() {
    let err = Instrument::new(
        vec![0.0, 1.0].into(),
        stage(vec![0.0, 1.0]),
        stage(vec![0.0, 1.0]),
        0.5,
        stage(vec![0.0, 1.0]),
        0,
        std::time::Duration::from_millis(5),
    )
    .err();
    assert_eq!(err, Some(InstrumentError::NoVoices));
}

#[test]
fn every_note_needs_a_positive_finite_pitch() {
    let freqs = Freqs::new([440.0; 128]).expect("clean");
    assert_eq!(freqs.hz(127), Some(440.0));
    assert_eq!(freqs.hz(128), None);
    for bad in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        let mut hz = [440.0; 128];
        hz[60] = bad;
        let err = Freqs::new(hz).err();
        assert!(
            matches!(err, Some(FreqsError::Hz { note: 60, .. })),
            "{err:?} for {bad}"
        );
    }
}

#[test]
fn every_envelope_point_is_checked() {
    for bad in [f32::NAN, f32::INFINITY, 1000.0, -0.1] {
        let err = build(vec![0.0, 1.0].into(), vec![0.0, bad, 1.0]).err();
        let Some(InstrumentError::Envelope { stage, t, .. }) = err else {
            panic!("{err:?} for {bad}");
        };
        assert_eq!((stage, t), ("attack", 0.5), "for {bad}");
    }
}

/// The first sample at or above `level`, walked one by one: the old scan
/// that `reach` replaces.
fn walk(segment: &Segment, level: f32, len: usize) -> usize {
    (0..len)
        .find(|&i| segment.along(i, len) >= level)
        .unwrap_or(len)
}

#[test]
fn reach_finds_the_walked_crossing() {
    let eased: Vec<f32> = (0..=8191).map(|k| (k as f32 / 8191.0).powi(3)).collect();
    let curves = [
        vec![0.0, 1.0],
        vec![0.0, 0.2, 0.9, 1.0],
        vec![0.3, 0.3, 1.0],
        eased,
    ];
    let levels = [
        -1.0,
        0.0,
        1e-6,
        0.1,
        0.25,
        0.3,
        0.5,
        0.9,
        0.999,
        1.0,
        1.5,
        f32::NAN,
    ];
    for curve in curves {
        let segment = stage(curve);
        for len in [0, 1, 2, 7, 480, 10_007] {
            for level in levels {
                assert_eq!(
                    segment.reach(level, len),
                    walk(&segment, level, len),
                    "level {level} len {len}"
                );
            }
        }
    }
}

#[test]
fn reach_finds_the_walked_crossing_on_a_long_attack() {
    // 2 s at 48 kHz over a baked curve at its most points
    let len = 96_000;
    let segment = stage((0..=8191).map(|k| (k as f32 / 8191.0).sqrt()).collect());
    for level in [0.01, 0.123, 0.5, 0.77, 0.9999, 1.0] {
        assert_eq!(
            segment.reach(level, len),
            walk(&segment, level, len),
            "{level}"
        );
    }
}

#[test]
fn reach_on_a_flat_curve_is_its_start_or_the_end() {
    let segment = stage(vec![0.4]);
    assert_eq!(segment.reach(0.4, 100), 0);
    assert_eq!(segment.reach(0.5, 100), 100);
}
