use ratatui::style::Color;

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

fn meter(cents: Option<f32>, knee: f32) -> Meter {
    Meter {
        cents,
        tolerances: TOLERANCES,
        knee,
        ink: INK,
    }
}

fn rendered(cents: Option<f32>, width: u16) -> Buffer {
    let area = Rect::new(0, 0, width, 1);
    let mut buffer = Buffer::empty(area);
    meter(cents, 5.0).render(area, &mut buffer);
    buffer
}

/// The cells not in the grid's color.
fn needle(buffer: &Buffer) -> Vec<u16> {
    (0..buffer.area.width)
        .filter(|&x| buffer[(x, 0)].fg != INK.grid)
        .collect()
}

#[test]
fn the_scale_runs_from_minus_one_to_one_and_clamps() {
    for knee in [0.0, 5.0] {
        assert_eq!(scale(0.0, knee), 0.0);
        assert!((scale(100.0, knee) - 1.0).abs() < 1e-5, "{knee}");
        assert!((scale(-100.0, knee) + 1.0).abs() < 1e-5, "{knee}");
        assert_eq!(scale(150.0, knee), scale(100.0, knee), "{knee}");
        assert_eq!(scale(-3.0, knee), -scale(3.0, knee), "{knee}");
    }
}

#[test]
fn a_knee_of_zero_is_even_throughout() {
    for cents in [1.0, 5.0, 25.0, 50.0, 75.0] {
        assert!((scale(cents, 0.0) - cents / 100.0).abs() < 1e-6, "{cents}");
    }
}

#[test]
fn a_knee_spreads_the_cents_near_the_note() {
    let inner = scale(1.0, 5.0) - scale(0.0, 5.0);
    let outer = scale(81.0, 5.0) - scale(80.0, 5.0);
    assert!(inner > 5.0 * outer, "{inner} {outer}");
    assert!(scale(5.0, 5.0) > scale(5.0, 0.0));
}

#[test]
fn a_reading_in_tune_sits_on_the_center() {
    assert_eq!(needle(&rendered(Some(0.0), 18)), [8]);
}

#[test]
fn the_needle_mirrors_about_the_center_and_the_ends_are_neighbors() {
    for knee in [0.0, 5.0] {
        let m = meter(None, knee);
        let center = m.dot(0.0, 18);
        assert_eq!(center, 17);
        for cents in [0.5, 1.0, 3.0, 5.0, 15.0, 50.0, 100.0] {
            assert_eq!(m.dot(cents, 18) + m.dot(-cents, 18), 2 * center, "{cents}");
        }
        // a dot is 6 cents even, under one near the note with a knee
        let least = if knee > 0.0 { 1.0 } else { 6.0 };
        assert!(m.dot(least, 18) > center, "{knee}");
        assert_eq!(m.dot(-100.0, 18), 0);
        assert_eq!(m.dot(100.0, 18), 34);
    }
}

#[test]
fn sharp_bars_right_of_center_and_flat_left() {
    let sharp = needle(&rendered(Some(30.0), 18));
    assert_eq!(sharp[0], 8);
    assert!(*sharp.last().unwrap() > 8);
    let flat = needle(&rendered(Some(-30.0), 18));
    assert_eq!(*flat.last().unwrap(), 8);
    assert!(flat[0] < 8);
}

#[test]
fn the_bar_grows_with_the_cents() {
    let long = |cents| needle(&rendered(Some(cents), 18)).len();
    assert!(long(10.0) <= long(30.0));
    assert!(long(30.0) < long(90.0));
}

#[test]
fn the_bar_draws_blocks_and_the_rest_braille() {
    let drawn = rendered(Some(60.0), 18);
    let bar = needle(&drawn);
    for x in 0..18 {
        let ch = drawn[(x, 0)].symbol().chars().next().unwrap();
        match bar.contains(&x) {
            true => assert!("█▌▐".contains(ch), "{x}: {ch:?}"),
            false => assert!(('\u{2801}'..='\u{28ff}').contains(&ch), "{x}: {ch:?}"),
        }
    }
}

#[test]
fn in_tune_lights_the_whole_row() {
    let lit = rendered(Some(0.5), 18);
    assert!((0..18).all(|x| lit[(x, 0)].bg == INK.exact));
    for cents in [Some(3.0), Some(-30.0), None] {
        let drawn = rendered(cents, 18);
        assert!((0..18).all(|x| drawn[(x, 0)].bg != INK.exact), "{cents:?}");
    }
}
