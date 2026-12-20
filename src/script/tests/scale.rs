//! Scales and their modes.

use super::*;

fn tones(scale: &str) -> Vec<i64> {
    eval(&format!("daw.scale.{scale}.tones"))
}

#[test]
fn modes_rotate_ionian() {
    assert_eq!(tones("ionian"), [0, 2, 4, 5, 7, 9, 11]);
    assert_eq!(tones("dorian"), [0, 2, 3, 5, 7, 9, 10]);
    assert_eq!(tones("phrygian"), [0, 1, 3, 5, 7, 8, 10]);
    assert_eq!(tones("lydian"), [0, 2, 4, 6, 7, 9, 11]);
    assert_eq!(tones("mixolydian"), [0, 2, 4, 5, 7, 9, 10]);
    assert_eq!(tones("aeolian"), [0, 2, 3, 5, 7, 8, 10]);
    assert_eq!(tones("locrian"), [0, 1, 3, 5, 6, 8, 10]);
    assert_eq!(tones("chromatic"), (0..12).collect::<Vec<_>>());
}

#[test]
fn a_mode_remembers_its_parent_and_degree() {
    let (same, degree, nickname): (bool, i64, String) = eval(
        "rawequal(daw.scale.dorian.parent, daw.scale.ionian), daw.scale.dorian.degree, daw.scale.dorian.nickname",
    );
    assert!(same);
    assert_eq!(degree, 2);
    assert_eq!(nickname, "halo");
}
