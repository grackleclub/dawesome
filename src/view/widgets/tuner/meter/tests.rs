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

fn meter(cents: Option<f32>) -> Meter {
    Meter {
        cents,
        tolerances: TOLERANCES,
        ink: INK,
    }
}

fn rendered(cents: Option<f32>, width: u16, height: u16) -> Buffer {
    let area = Rect::new(0, 0, width, height);
    let mut buffer = Buffer::empty(area);
    meter(cents).render(area, &mut buffer);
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
    assert_eq!(scale(0.0, 5.0), 0.0);
    assert!((scale(50.0, 5.0) - 1.0).abs() < 1e-5);
    assert!((scale(-50.0, 5.0) + 1.0).abs() < 1e-5);
    assert_eq!(scale(80.0, 5.0), scale(50.0, 5.0));
    assert_eq!(scale(-3.0, 5.0), -scale(3.0, 5.0));
}

#[test]
fn the_scale_spreads_the_cents_near_the_note() {
    // a cent within the knee takes more room than one far out
    let inner = scale(1.0, 5.0) - scale(0.0, 5.0);
    let outer = scale(41.0, 5.0) - scale(40.0, 5.0);
    assert!(inner > 5.0 * outer, "{inner} {outer}");
    // the knee is where half the room is spent on a tenth of the cents
    assert!(scale(5.0, 5.0) < 0.5);
    assert!(scale(15.0, 5.0) > 0.5);
}

#[test]
fn a_reading_in_tune_sits_on_the_center() {
    let drawn = rendered(Some(0.0), 18, 1);
    assert_eq!(needle(&drawn), [8]);
}

#[test]
fn the_needle_mirrors_about_the_center() {
    let m = meter(None);
    let center = m.dot(0.0, 18);
    assert_eq!(center, 17);
    for cents in [0.5, 1.0, 3.0, 5.0, 15.0, 30.0, 50.0] {
        assert_eq!(m.dot(cents, 18) + m.dot(-cents, 18), 2 * center, "{cents}");
        assert!(m.dot(cents, 18) > center, "{cents}");
    }
    assert_eq!(m.dot(-50.0, 18), 0);
    assert_eq!(m.dot(50.0, 18), 34);
    assert_eq!(m.dot(90.0, 18), 34);
}

#[test]
fn a_cent_moves_the_needle_on_a_small_meter() {
    let m = meter(None);
    assert!(m.dot(1.0, 18) > m.dot(0.0, 18));
}

#[test]
fn sharp_draws_right_of_center_and_flat_left() {
    assert!(needle(&rendered(Some(10.0), 18, 1))[0] > 8);
    assert!(needle(&rendered(Some(-10.0), 18, 1))[0] < 8);
}

#[test]
fn every_cell_draws_braille() {
    let drawn = rendered(Some(3.0), 18, 1);
    for x in 0..18 {
        let ch = drawn[(x, 0)].symbol().chars().next().unwrap();
        assert!(('\u{2801}'..='\u{28ff}').contains(&ch), "{x}: {ch:?}");
    }
}

#[test]
fn a_wide_meter_labels_its_ticks_and_a_narrow_one_does_not() {
    let wide = rendered(None, 40, 2);
    let labels: String = (0..40).map(|x| wide[(x, 1)].symbol()).collect();
    let words: Vec<&str> = labels.split_whitespace().collect();
    assert_eq!(words, ["-50", "-15", "-5", "0", "+5", "+15", "+50"]);
    let narrow = rendered(None, 18, 2);
    assert!((0..18).all(|x| narrow[(x, 1)].symbol() == " "));
}
