use super::*;

fn drawn(reading: Option<Reading>, width: u16, height: u16) -> Vec<String> {
    let area = Rect::new(0, 0, width, height);
    let mut buffer = Buffer::empty(area);
    Tuner { reading }.render(area, &mut buffer);
    (0..height)
        .map(|y| (0..width).map(|x| buffer[(x, y)].symbol()).collect())
        .collect()
}

const A4: Reading = Reading {
    note: "A",
    octave: 4,
    cents: 3,
    hz: 440.0,
};

#[test]
fn a_reading_draws_its_note_octave_cents_and_hz_right_aligned() {
    let c3 = Reading {
        note: "C#",
        octave: 3,
        cents: -12,
        hz: 137.632,
    };
    for (reading, width, want) in [
        (A4, 13, "  A4+3  440.0"),
        (Reading { cents: 0, ..A4 }, 11, "A4+0  440.0"),
        (c3, 13, "C#3-12  137.6"),
    ] {
        assert_eq!(
            drawn(Some(reading), width, 2),
            [want, " ".repeat(width.into()).as_str()]
        );
    }
}

#[test]
fn no_reading_draws_a_dash() {
    assert_eq!(drawn(None, 1, 1), ["—"]);
    assert_eq!(drawn(None, 3, 1), ["  —"]);
}

#[test]
fn a_narrow_row_cuts_the_reading_at_its_right() {
    assert_eq!(drawn(Some(A4), 6, 1), ["A4+3  "]);
    assert_eq!(drawn(Some(A4), 0, 0), Vec::<String>::new());
}
