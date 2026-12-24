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
        span: 50.0,
        knee,
        ticks: Ticks { major: 0, inner: 0 },
        ink: INK,
    }
}

fn rendered(cents: Option<f32>, width: u16) -> Buffer {
    let area = Rect::new(0, 0, width, 1);
    let mut buffer = Buffer::empty(area);
    meter(cents, 5.0).render(area, &mut buffer);
    buffer
}

fn row(buffer: &Buffer) -> String {
    (0..buffer.area.width)
        .map(|x| buffer[(x, 0)].symbol())
        .collect()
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
        assert_eq!(scale(0.0, 50.0, knee), 0.0);
        assert!((scale(50.0, 50.0, knee) - 1.0).abs() < 1e-5, "{knee}");
        assert!((scale(-50.0, 50.0, knee) + 1.0).abs() < 1e-5, "{knee}");
        assert_eq!(scale(80.0, 50.0, knee), scale(50.0, 50.0, knee), "{knee}");
        assert_eq!(scale(-3.0, 50.0, knee), -scale(3.0, 50.0, knee), "{knee}");
    }
}

#[test]
fn a_knee_of_zero_is_even_throughout() {
    for cents in [1.0, 5.0, 25.0, 40.0] {
        assert!(
            (scale(cents, 50.0, 0.0) - cents / 50.0).abs() < 1e-6,
            "{cents}"
        );
    }
}

#[test]
fn a_knee_spreads_the_cents_near_the_note() {
    let inner = scale(1.0, 50.0, 5.0) - scale(0.0, 50.0, 5.0);
    let outer = scale(41.0, 50.0, 5.0) - scale(40.0, 50.0, 5.0);
    assert!(inner > 5.0 * outer, "{inner} {outer}");
    assert!(scale(5.0, 50.0, 5.0) > scale(5.0, 50.0, 0.0));
}

#[test]
fn no_reading_draws_the_track_and_a_hollow_center() {
    let drawn = rendered(None, 9);
    assert_eq!(row(&drawn), "────○────");
    // at rest, the center in the near band's color
    assert_eq!(needle(&drawn), [4]);
    assert_eq!(drawn[(4, 0)].fg, INK.near);
}

#[test]
fn off_pitch_cuts_the_center_dot_from_its_band() {
    let drawn = rendered(Some(3.0), 9);
    let center = &drawn[(4, 0)];
    assert_eq!(center.symbol(), "●");
    assert_eq!(center.fg, INK.near);
    assert!(center.modifier.contains(Modifier::REVERSED));
}

#[test]
fn in_tune_fills_only_the_center() {
    let drawn = rendered(Some(0.5), 11);
    assert_eq!(row(&drawn), "─────●─────");
    assert_eq!(drawn[(5, 0)].fg, INK.exact);
    assert_eq!(drawn[(5, 0)].bg, Color::Reset);
}

#[test]
fn sharp_bars_right_and_flat_left_in_half_cells() {
    // 4 cells either side of 9: 8 half cells over 50 cents
    for (cents, want) in [
        (6.25, "────●▌───"),
        (12.5, "────●█───"),
        (25.0, "────●██──"),
        (50.0, "────●████"),
        (-6.25, "───▐●────"),
        (-25.0, "──██●────"),
    ] {
        let area = Rect::new(0, 0, 9, 1);
        let mut drawn = Buffer::empty(area);
        Meter {
            cents: Some(cents),
            ..meter(None, 0.0)
        }
        .render(area, &mut drawn);
        assert_eq!(row(&drawn), want, "{cents}");
    }
    let m = meter(None, 0.0);
    assert_eq!(m.reach(30.0, 9), -m.reach(-30.0, 9));
}

#[test]
fn the_bar_takes_its_band_color() {
    let drawn = rendered(Some(30.0), 18);
    let bar: Vec<u16> = (9..18).filter(|&x| drawn[(x, 0)].symbol() != "─").collect();
    assert!(!bar.is_empty());
    assert!(bar.iter().all(|&x| drawn[(x, 0)].fg == INK.none));
}

#[test]
fn a_knee_moves_a_cent_further_than_even() {
    assert!(meter(None, 5.0).reach(1.0, 18) > meter(None, 0.0).reach(1.0, 18));
}

#[test]
fn long_ticks_every_major_one_short_inside_and_the_bar_covers_them() {
    let ticks = Ticks {
        major: 10,
        inner: 5,
    };
    // 20 cells either side of 41: 2 cells for 5 cents, even throughout
    let draw = |cents| {
        let area = Rect::new(0, 0, 41, 1);
        let mut drawn = Buffer::empty(area);
        Meter {
            cents,
            ticks,
            ..meter(None, 0.0)
        }
        .render(area, &mut drawn);
        drawn
    };
    assert_eq!(
        row(&draw(None)),
        "┼───┼───┼───┼───┼─┴─○─┴─┼───┼───┼───┼───┼"
    );
    let barred = draw(Some(20.0));
    assert_eq!(row(&barred), "┼───┼───┼───┼───┼─┴─●████████───┼───┼───┼");
    assert_eq!(needle(&draw(None)), [20]);
}

#[test]
fn no_ticks_leave_the_track_plain() {
    assert_eq!(row(&rendered(None, 9)), "────○────");
}
