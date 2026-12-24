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

const NAMES: [Option<&str>; 3] = [Some("G♯4"), Some("A4"), Some("A♯4")];

fn rendered(reading: Option<Reading>, names: [Option<&str>; 3], width: u16, height: u16) -> Buffer {
    let area = Rect::new(0, 0, width, height);
    let mut buffer = Buffer::empty(area);
    Tuner {
        reading,
        names,
        tolerances: TOLERANCES,
        scale: Scale {
            span: 50,
            tick: 10,
            fine: 5,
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

#[test]
fn the_note_sits_over_the_center_between_its_neighbors() {
    let drawn = rendered(Some(A4), NAMES, 18, 2);
    assert_eq!(line(&drawn, 0), "G♯4     A4    A♯4 ");
    assert_eq!(drawn[(0, 0)].fg, INK.grid);
    assert_eq!(drawn[(16, 0)].fg, INK.grid);
}

#[test]
fn neighbors_that_would_touch_the_note_are_left_off() {
    let drawn = rendered(Some(A4), NAMES, 8, 1);
    assert_eq!(line(&drawn, 0), "   A4   ");
}

#[test]
fn notes_without_names_draw_their_midi_numbers() {
    let drawn = rendered(Some(A4), [None; 3], 18, 1);
    assert_eq!(line(&drawn, 0), "68      69     70 ");
}

#[test]
fn no_reading_draws_a_centered_dash_and_no_needle() {
    let drawn = rendered(None, NAMES, 18, 2);
    assert_eq!(
        line(&drawn, 0),
        format!("{}—{}", " ".repeat(8), " ".repeat(9))
    );
    assert_eq!(drawn[(8, 0)].fg, INK.none);
    assert!((0..18).all(|x| x == 8 || drawn[(x, 1)].fg == INK.grid));
    assert_eq!(drawn[(8, 1)].fg, INK.near);
}

#[test]
fn the_note_and_needle_take_the_color_of_their_band() {
    for (cents, color) in [
        (0.5, INK.exact),
        (-1.0, INK.exact),
        (3.0, INK.near),
        (-10.0, INK.off),
        (15.0, INK.off),
        (30.0, INK.none),
    ] {
        let drawn = rendered(Some(Reading { cents, ..A4 }), NAMES, 18, 2);
        assert_eq!(drawn[(8, 0)].fg, color, "{cents}");
        assert_eq!(drawn[(8, 1)].fg, color, "{cents}");
    }
}

#[test]
fn an_empty_area_draws_nothing() {
    let drawn = rendered(Some(A4), NAMES, 0, 0);
    assert!(drawn.content.is_empty());
}

#[test]
fn in_tune_the_note_sits_on_its_color() {
    let lit = rendered(Some(Reading { cents: 0.5, ..A4 }), NAMES, 18, 2);
    // all but a cell at either end; the neighbors give way
    for x in 1..=16 {
        assert!(lit[(x, 0)].modifier.contains(Modifier::REVERSED), "{x}");
        assert_eq!(lit[(x, 0)].fg, INK.exact, "{x}");
    }
    assert!(!lit[(0, 0)].modifier.contains(Modifier::REVERSED));
    assert!(!lit[(17, 0)].modifier.contains(Modifier::REVERSED));
    assert_eq!(line(&lit, 0), "        A4        ");
    let near = rendered(Some(Reading { cents: 3.0, ..A4 }), NAMES, 18, 2);
    assert!((0..18).all(|x| !near[(x, 0)].modifier.contains(Modifier::REVERSED)));
}

#[test]
fn the_note_is_always_bold() {
    for cents in [0.5, 3.0, 10.0, 30.0] {
        let drawn = rendered(Some(Reading { cents, ..A4 }), NAMES, 18, 2);
        assert!(drawn[(8, 0)].modifier.contains(Modifier::BOLD), "{cents}");
        assert!(!drawn[(0, 0)].modifier.contains(Modifier::BOLD), "{cents}");
    }
}
