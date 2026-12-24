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

#[test]
fn a_reading_draws_its_name_left_and_its_cents_and_hz_right() {
    let drawn = rendered(Some(A4), Some("A4"), 20, 2);
    assert_eq!(line(&drawn, 0), "A4      +3.0¢  440.8");
}

#[test]
fn a_narrow_line_drops_the_hz_then_the_cents() {
    let drawn = rendered(Some(A4), Some("A4"), 10, 1);
    assert_eq!(line(&drawn, 0), "A4   +3.0¢");
    let drawn = rendered(Some(A4), Some("A4"), 7, 1);
    assert_eq!(line(&drawn, 0), "A4     ");
}

#[test]
fn a_note_without_a_name_draws_its_midi_number() {
    let drawn = rendered(Some(A4), None, 20, 1);
    assert!(line(&drawn, 0).starts_with("69 "));
}

#[test]
fn no_reading_draws_a_dash_and_no_needle() {
    let drawn = rendered(None, None, 18, 2);
    assert_eq!(line(&drawn, 0), format!("—{}", " ".repeat(17)));
    assert_eq!(drawn[(0, 0)].fg, INK.none);
    assert!((0..18).all(|x| drawn[(x, 1)].fg == INK.grid));
}

#[test]
fn the_name_and_needle_take_the_color_of_their_band() {
    for (cents, color) in [
        (0.5, INK.exact),
        (-1.0, INK.exact),
        (3.0, INK.near),
        (-10.0, INK.off),
        (15.0, INK.off),
        (30.0, INK.none),
    ] {
        let drawn = rendered(Some(Reading { cents, ..A4 }), Some("A4"), 18, 2);
        assert_eq!(drawn[(0, 0)].fg, color, "{cents}");
        assert!((0..18).any(|x| drawn[(x, 1)].fg == color), "{cents}");
    }
}

#[test]
fn an_empty_area_draws_nothing() {
    let drawn = rendered(Some(A4), Some("A4"), 0, 0);
    assert!(drawn.content.is_empty());
}
