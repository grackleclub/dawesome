use super::*;

const FLOORS: [(u16, u16); 4] = [(16, 2), (16, 2), (1, 1), (5, 1)];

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
        floors: &FLOORS,
    }
}

fn drawn_tiny(monitor: Monitor, width: u16, height: u16) -> String {
    drawn(tiny(monitor), width, height)
}

fn drawn_gain(level: f32, clipped: bool) -> String {
    let area = Rect::new(0, 0, 1, 1);
    let mut buffer = Buffer::empty(area);
    Gain { level, clipped }.render(area, &mut buffer);
    rows(&buffer, area)
}

#[test]
fn a_scope_below_its_floor_draws_its_letter() {
    assert_eq!(
        drawn_tiny(Monitor::Scope, 15, 2),
        "o              \n               "
    );
}

#[test]
fn each_monitor_below_its_floor_draws_its_letter() {
    assert_eq!(drawn_tiny(Monitor::Spectrum, 16, 1).trim_end(), "s");
    assert_eq!(drawn_tiny(Monitor::Tuner, 4, 1).trim_end(), "t");
}

#[test]
fn a_scope_at_its_floor_draws_the_wave() {
    let wave: Vec<f32> = (0..32)
        .map(|i| if i % 2 == 0 { 0.9 } else { -0.9 })
        .collect();
    let shown = drawn(
        Tiny {
            wave: &wave,
            ..tiny(Monitor::Scope)
        },
        16,
        2,
    );
    assert!(!shown.starts_with('o'), "{shown:?}");
    assert!(shown
        .chars()
        .any(|c| ('\u{2801}'..='\u{28ff}').contains(&c)));
}

#[test]
fn a_spectrum_at_its_floor_draws_bars() {
    let amplitudes = vec![1.0; 65];
    let shown = drawn(
        Tiny {
            amplitudes: &amplitudes,
            ..tiny(Monitor::Spectrum)
        },
        16,
        2,
    );
    assert!(shown.contains('█'), "{shown:?}");
}

#[test]
fn gain_is_one_cell() {
    assert_eq!(drawn_gain(1.0, false), "█");
    assert_eq!(drawn_gain(0.0, false), "▁");
}

#[test]
fn gain_clipped_is_red() {
    let area = Rect::new(0, 0, 1, 1);
    let mut buffer = Buffer::empty(area);
    Gain {
        level: 1.0,
        clipped: true,
    }
    .render(area, &mut buffer);
    assert_eq!(buffer[(0, 0)].fg, Color::Red);
}

#[test]
fn a_tuner_without_a_reading_shows_a_dash() {
    assert_eq!(drawn_tiny(Monitor::Tuner, 5, 1).trim_end(), "—");
}

#[test]
fn a_tuner_shows_its_reading() {
    let shown = drawn(
        Tiny {
            reading: Some("A4 +3"),
            ..tiny(Monitor::Tuner)
        },
        5,
        1,
    );
    assert_eq!(shown, "A4 +3");
}

#[test]
fn a_one_cell_area_never_panics() {
    for m in [
        Monitor::Scope,
        Monitor::Spectrum,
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
        Monitor::Scope,
        Monitor::Spectrum,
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
    assert_eq!(drawn_gain(f32::NAN, false), "▁");
}
