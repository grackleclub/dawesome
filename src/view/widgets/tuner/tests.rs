use super::*;

const TOLERANCES: Tolerances = Tolerances {
    exact: 1.0,
    near: 5.0,
    off: 15.0,
};

const INK: Ink = Ink {
    exact: Color::Green,
    near: Color::Blue,
    off: Color::Yellow,
    none: Color::Gray,
    grid: Color::DarkGray,
};

const A4: Reading = Reading {
    note: 69,
    cents: 3.0,
    hz: 440.76,
};

fn rendered(reading: Option<Reading>, name: Option<&str>, width: u16, height: u16) -> Buffer {
    let area = Rect::new(0, 0, width, height);
    let mut buffer = Buffer::empty(area);
    Tuner {
        reading,
        name,
        tolerances: TOLERANCES,
        scale: Scale {
            span: 50,
            tick: 10,
            fine: 5,
            zoom: 2,
        },
        pill_inset: 1,
        ink: INK,
    }
    .render(area, &mut buffer);
    buffer
}

fn line(buffer: &Buffer, y: u16) -> String {
    (0..buffer.area.width)
        .map(|x| buffer[(x, y)].symbol())
        .collect()
}

fn at(cents: f32) -> Option<Reading> {
    Some(Reading { cents, ..A4 })
}

#[test]
fn sharp_the_cents_sit_at_the_right_end_uncolored() {
    let drawn = rendered(at(3.0), Some("A4"), 21, 2);
    assert_eq!(line(&drawn, 0), "         A4        3¢");
    assert_eq!(drawn[(20, 0)].fg, Color::Reset);
}

#[test]
fn flat_the_cents_sit_at_the_left_end_padded_to_three() {
    let drawn = rendered(at(-12.4), Some("A4"), 21, 2);
    assert_eq!(line(&drawn, 0), "12¢      A4          ");
    let drawn = rendered(at(-7.0), Some("A4"), 21, 2);
    assert_eq!(line(&drawn, 0), " 7¢      A4          ");
}

#[test]
fn the_cents_sit_at_the_meters_end_short_of_the_areas() {
    // 25 wide: the meter takes 10 cells either side of 12
    let drawn = rendered(at(30.0), Some("A4"), 25, 2);
    assert_eq!(line(&drawn, 0), "           A4       30¢  ");
}

#[test]
fn cents_that_would_touch_the_note_are_left_off() {
    let drawn = rendered(at(9.0), Some("A4"), 8, 1);
    assert_eq!(line(&drawn, 0), "   A4   ");
}

#[test]
fn a_note_without_a_name_draws_its_midi_number() {
    let drawn = rendered(at(3.0), None, 21, 1);
    assert_eq!(line(&drawn, 0), "         69        3¢");
}

#[test]
fn no_reading_draws_a_centered_dash_and_an_idle_meter() {
    let drawn = rendered(None, Some("A4"), 21, 2);
    assert_eq!(
        line(&drawn, 0),
        format!("{}—{}", " ".repeat(10), " ".repeat(10))
    );
    assert_eq!(drawn[(10, 0)].fg, INK.none);
    assert!((0..21).all(|x| x == 10 || drawn[(x, 1)].fg == INK.grid));
    assert_eq!(drawn[(10, 1)].fg, INK.near);
}

#[test]
fn the_needle_takes_its_bands_color_and_the_note_none() {
    for (cents, color) in [
        (0.5, INK.exact),
        (-1.0, INK.exact),
        (3.0, INK.near),
        (-10.0, INK.off),
        (15.0, INK.off),
        (30.0, INK.none),
    ] {
        let drawn = rendered(at(cents), Some("A4"), 21, 2);
        if cents.abs() > TOLERANCES.exact {
            assert_eq!(drawn[(10, 0)].fg, Color::Reset, "{cents}");
        }
        assert_eq!(drawn[(10, 1)].fg, color, "{cents}");
    }
}

#[test]
fn an_empty_area_draws_nothing() {
    let drawn = rendered(Some(A4), Some("A4"), 0, 0);
    assert!(drawn.content.is_empty());
}

#[test]
fn in_tune_the_note_sits_on_its_color() {
    let lit = rendered(at(0.5), Some("A4"), 21, 2);
    // all but a cell at either end, over any cents
    for x in 1..=19 {
        assert!(lit[(x, 0)].modifier.contains(Modifier::REVERSED), "{x}");
        assert_eq!(lit[(x, 0)].fg, INK.exact, "{x}");
    }
    assert!(!lit[(0, 0)].modifier.contains(Modifier::REVERSED));
    assert!(!lit[(20, 0)].modifier.contains(Modifier::REVERSED));
    assert_eq!(line(&lit, 0), "         A4          ");
    let near = rendered(at(3.0), Some("A4"), 21, 2);
    assert!((0..21).all(|x| !near[(x, 0)].modifier.contains(Modifier::REVERSED)));
}

#[test]
fn the_note_is_always_bold_and_its_cents_are_not() {
    for cents in [0.5, 3.0, 10.0, 30.0] {
        let drawn = rendered(at(cents), Some("A4"), 21, 2);
        assert!(drawn[(10, 0)].modifier.contains(Modifier::BOLD), "{cents}");
        assert!(!drawn[(20, 0)].modifier.contains(Modifier::BOLD), "{cents}");
    }
}

#[test]
fn in_tune_a_name_wider_than_the_area_stays_inside_it() {
    let area = Rect::new(0, 0, 6, 2);
    let mut drawn = Buffer::empty(area);
    // the tuner takes the first 2 cells of 6
    Tuner {
        reading: at(0.2),
        name: Some("C♯4"),
        tolerances: TOLERANCES,
        scale: Scale {
            span: 50,
            tick: 10,
            fine: 5,
            zoom: 2,
        },
        pill_inset: 0,
        ink: INK,
    }
    .render(Rect::new(0, 0, 2, 2), &mut drawn);
    assert!((2..6).all(|x| drawn[(x, 0)].modifier.is_empty()));
}
