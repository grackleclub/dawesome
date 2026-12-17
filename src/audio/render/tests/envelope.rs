use super::*;

#[test]
fn envelope_walks_every_stage_in_order() {
    let mut note = note(instrument());
    let got: Vec<f32> = (0..12).map(|_| note.envelope()).collect();
    assert_eq!(
        got,
        vec![
            0.0, 0.5, // attack
            1.0, 0.85, // decay
            0.7, 0.7, 0.7, 0.7, // sustain, held 4 samples
            0.7, 0.35, // release
            0.0, 0.0, // done
        ]
    );
}

#[test]
fn a_stage_longer_than_its_curve_reads_between_points() {
    // two points stretched over 1 s, 4 samples at 4 Hz
    let instrument = Parts {
        attack: Segment {
            curve: vec![0.0, 1.0],
            ms: 1000.0,
        },
        ..parts()
    };
    let mut note = note(instrument.build());
    let got: Vec<f32> = (0..4).map(|_| note.envelope()).collect();
    assert_eq!(got, [0.0, 0.25, 0.5, 0.75]);
}

#[test]
fn zero_length_segment_falls_through() {
    let instrument = Parts {
        attack: stage(&[]),
        ..parts()
    };
    // with no attack samples the first value must come from decay
    assert_eq!(note(instrument.build()).envelope(), 1.0);
}

#[test]
fn release_resumes_from_the_current_level() {
    let mut note = note(instrument());
    assert_eq!(note.envelope(), 0.0);
    assert_eq!(note.envelope(), 0.5);

    // lifted mid-attack: release must start at 0.5, not jump to sustain
    note.off();
    assert!((note.envelope() - 0.5).abs() < 1e-6);
}

// a voice stolen mid-release hands its level to the next note, so the
// level has to follow the release down rather than stay at sustain
#[test]
fn release_tracks_the_falling_level() {
    let mut note = note(instrument());
    for _ in 0..5 {
        note.envelope(); // attack, decay, into sustain
    }
    note.off();

    assert_eq!(note.envelope(), 0.7);
    assert_eq!(note.envelope(), 0.35);
    assert_eq!(note.level, 0.35);

    note.envelope(); // release exhausted
    assert_eq!(note.level, 0.0);
}
