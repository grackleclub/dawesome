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

const SCALE: Scale = Scale {
    span: 50,
    tick: 10,
    fine: 5,
    zoom: 2,
};

fn rendered(cents: Option<f32>, width: u16) -> Buffer {
    let area = Rect::new(0, 0, width, 1);
    let mut buffer = Buffer::empty(area);
    Meter {
        cents,
        tolerances: TOLERANCES,
        scale: SCALE,
        ink: INK,
    }
    .render(area, &mut buffer);
    buffer
}

fn row(buffer: &Buffer) -> String {
    (0..buffer.area.width)
        .map(|x| buffer[(x, 0)].symbol())
        .collect()
}

#[test]
fn at_21_a_cell_per_fine_cent_then_one_per_long_tick() {
    assert_eq!(row(&rendered(None, 21)), "┼┼┼┼┼┴┴┴┴┴○┴┴┴┴┴┼┼┼┼┼");
    assert_eq!(
        Fit::new(SCALE, 21),
        Fit::Ticked {
            per: 1,
            first: 1,
            step: 1,
            cells: 10
        }
    );
}

#[test]
fn wider_the_long_ticks_spread_then_the_fine_cents_zoom() {
    assert_eq!(row(&rendered(None, 29)), "┼─┼─┼─┼─┼┴┴┴┴┴○┴┴┴┴┴┼─┼─┼─┼─┼");
    assert_eq!(
        row(&rendered(None, 41)),
        " ┼─┼─┼─┼─┼┴─┴─┴─┴─┴─○─┴─┴─┴─┴─┴┼─┼─┼─┼─┼ "
    );
    assert_eq!(
        Fit::new(SCALE, 201),
        Fit::Ticked {
            per: 2,
            first: 10,
            step: 20,
            cells: 100
        }
    );
    // past zoom's cells a cent, the rest is blank
    assert_eq!(Fit::new(SCALE, 300).cells(), 100);
}

#[test]
fn cells_past_the_span_are_blank() {
    let drawn = rendered(None, 24);
    assert_eq!(row(&drawn), " ┼┼┼┼┼┴┴┴┴┴○┴┴┴┴┴┼┼┼┼┼  ");
}

#[test]
fn too_narrow_for_ticks_the_track_is_even_and_plain() {
    assert_eq!(row(&rendered(None, 9)), "────○────");
    assert_eq!(Fit::new(SCALE, 20), Fit::Even { cells: 9 });
}

#[test]
fn no_reading_draws_a_hollow_center_in_near() {
    let drawn = rendered(None, 9);
    assert_eq!(drawn[(4, 0)].fg, INK.near);
    assert!((0..9)
        .filter(|&x| x != 4)
        .all(|x| drawn[(x, 0)].fg == INK.grid));
}

#[test]
fn the_bar_covers_the_ticks_in_half_cells_either_side() {
    for (cents, want) in [
        (3.0, "┼┼┼┼┼┴┴┴┴┴●███┴┴┼┼┼┼┼"),
        (7.5, "┼┼┼┼┼┴┴┴┴┴●█████▌┼┼┼┼"),
        (30.0, "┼┼┼┼┼┴┴┴┴┴●████████┼┼"),
        (80.0, "┼┼┼┼┼┴┴┴┴┴●██████████"),
        (-2.5, "┼┼┼┼┼┴┴▐██●┴┴┴┴┴┼┼┼┼┼"),
        (-12.5, "┼┼┼▐██████●┴┴┴┴┴┼┼┼┼┼"),
    ] {
        assert_eq!(row(&rendered(Some(cents), 21)), want, "{cents}");
    }
}

#[test]
fn off_pitch_cuts_the_center_dot_from_its_band() {
    let drawn = rendered(Some(3.0), 21);
    let center = &drawn[(10, 0)];
    assert_eq!(center.symbol(), "●");
    assert_eq!(center.fg, INK.near);
    assert!(center.modifier.contains(Modifier::REVERSED));
}

#[test]
fn in_tune_fills_only_the_center() {
    let drawn = rendered(Some(0.2), 21);
    assert_eq!(row(&drawn), "┼┼┼┼┼┴┴┴┴┴●┴┴┴┴┴┼┼┼┼┼");
    assert_eq!(drawn[(10, 0)].fg, INK.exact);
    assert_eq!(drawn[(10, 0)].bg, Color::Reset);
}

#[test]
fn the_bar_takes_its_band_color() {
    let drawn = rendered(Some(30.0), 21);
    assert!((11..19).all(|x| drawn[(x, 0)].fg == INK.none));
}

#[test]
fn either_side_mirrors() {
    let m = Meter {
        cents: None,
        tolerances: TOLERANCES,
        scale: SCALE,
        ink: INK,
    };
    let fit = Fit::new(SCALE, 41);
    for cents in [0.5, 2.5, 7.0, 33.0] {
        assert_eq!(m.reach(cents, fit), -m.reach(-cents, fit), "{cents}");
    }
}
