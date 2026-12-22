use super::*;

fn rows(buffer: &Buffer, area: Rect) -> String {
    (0..area.height)
        .map(|y| {
            (0..area.width)
                .map(|x| buffer[(x, y)].symbol().to_string())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn drawn(tiny: Tiny, width: u16, height: u16) -> String {
    let area = Rect::new(0, 0, width, height);
    let mut buffer = Buffer::empty(area);
    tiny.render(area, &mut buffer);
    rows(&buffer, area)
}

fn tiny(monitor: Monitor) -> Tiny<'static> {
    Tiny {
        monitor,
        wave: &[],
        amplitudes: &[],
        level: 0.0,
        clipped: false,
        reading: None,
        floor_db: -60.0,
        quiet: Color::Blue,
    }
}

fn drawn_tiny(monitor: Monitor, width: u16, height: u16) -> String {
    drawn(tiny(monitor), width, height)
}

fn drawn_gain(level: f32, clipped: bool) -> String {
    let area = Rect::new(0, 0, 4, 2);
    let mut buffer = Buffer::empty(area);
    Gain {
        level,
        clipped,
        quiet: Color::Blue,
    }
    .render(area, &mut buffer);
    rows(&buffer, area)
}

#[test]
fn a_scope_draws_the_wave() {
    let wave: Vec<f32> = (0..32)
        .map(|i| if i % 2 == 0 { 0.9 } else { -0.9 })
        .collect();
    let shown = drawn(
        Tiny {
            wave: &wave,
            ..tiny(Monitor::Oscilloscope)
        },
        16,
        2,
    );
    assert!(shown
        .chars()
        .any(|c| ('\u{2801}'..='\u{28ff}').contains(&c)));
}

#[test]
fn a_spectrum_draws_bars() {
    let amplitudes = vec![1.0; 65];
    let shown = drawn(
        Tiny {
            amplitudes: &amplitudes,
            ..tiny(Monitor::Spectrograph)
        },
        16,
        2,
    );
    assert!(shown.contains('█'), "{shown:?}");
}

#[test]
fn gain_is_a_two_cell_bar_up_the_middle() {
    assert_eq!(drawn_gain(1.0, false), " ██ \n ██ ");
    assert_eq!(drawn_gain(0.5, false), "    \n ██ ");
    assert_eq!(drawn_gain(0.25, false), "    \n ▄▄ ");
}

#[test]
fn gain_below_its_floor_is_a_thin_bar_in_the_quiet_colour() {
    for level in [0.0, 0.01, f32::NAN] {
        assert_eq!(drawn_gain(level, false), "    \n ▁▁ ", "{level}");
    }
    let area = Rect::new(0, 0, 4, 2);
    let mut buffer = Buffer::empty(area);
    Gain {
        level: 0.0,
        clipped: false,
        quiet: Color::Blue,
    }
    .render(area, &mut buffer);
    assert_eq!(buffer[(1, 1)].fg, Color::Blue);
    assert_eq!(buffer[(2, 1)].fg, Color::Blue);
}

#[test]
fn gain_clipped_is_red() {
    let area = Rect::new(0, 0, 2, 1);
    let mut buffer = Buffer::empty(area);
    Gain {
        level: 1.0,
        clipped: true,
        quiet: Color::Blue,
    }
    .render(area, &mut buffer);
    assert_eq!(buffer[(0, 0)].fg, Color::Red);
    assert_eq!(buffer[(0, 0)].symbol(), "█");
}

#[test]
fn a_tuner_without_a_reading_shows_a_dash() {
    assert_eq!(drawn_tiny(Monitor::Tuner, 1, 1), "—");
}

#[test]
fn a_tuner_right_aligns_its_reading_on_one_line() {
    let shown = drawn(
        Tiny {
            reading: Some("A4+3  440.0"),
            ..tiny(Monitor::Tuner)
        },
        13,
        2,
    );
    assert_eq!(shown, "  A4+3  440.0\n             ");
}

#[test]
fn a_one_cell_area_never_panics() {
    for m in [
        Monitor::Oscilloscope,
        Monitor::Spectrograph,
        Monitor::Gain,
        Monitor::Tuner,
    ] {
        drawn_tiny(m, 1, 1);
        drawn_tiny(m, 0, 0);
    }
}

#[test]
fn non_finite_samples_never_panic() {
    let bad = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.5];
    for m in [
        Monitor::Oscilloscope,
        Monitor::Spectrograph,
        Monitor::Gain,
        Monitor::Tuner,
    ] {
        for (w, h) in [(1, 1), (16, 2), (40, 4)] {
            drawn(
                Tiny {
                    wave: &bad,
                    amplitudes: &bad,
                    level: f32::NAN,
                    ..tiny(m)
                },
                w,
                h,
            );
            drawn(
                Tiny {
                    level: f32::INFINITY,
                    ..tiny(m)
                },
                w,
                h,
            );
        }
    }
    // read as silence: the floor bar
    assert_eq!(drawn_gain(f32::NAN, false), "    \n ▁▁ ");
}
