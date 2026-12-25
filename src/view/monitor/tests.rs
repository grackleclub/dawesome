use super::*;
use crate::graph::Monitor;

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
    with(monitor, &[], 0.0)
}

fn with(monitor: Monitor, samples: &[f32], level: f32) -> Tiny<'_> {
    match monitor {
        Monitor::Oscilloscope => Tiny::Scope {
            wave: samples,
            trace: Color::Green,
            grid: Color::DarkGray,
        },
        Monitor::Spectrum => Tiny::Spectrum {
            amplitudes: samples,
            floor_db: -60.0,
            bars: Color::Cyan,
            floor: Color::Cyan,
        },
        Monitor::Peak => Tiny::Peak {
            level,
            clipped: false,
            quiet: Color::Blue,
            ink: Color::Green,
            warn: Color::Yellow,
            warn_at: 1.0,
            clip: Color::Red,
        },
        Monitor::PeakHistory => Tiny::PeakHistory {
            frames: [&[], &[]],
            ink: Color::Green,
            clip: Color::Red,
            quiet: Color::Blue,
        },
        Monitor::Tuner => crate::view::monitor::tuner_tiny(None, None),
    }
}

fn drawn_tiny(monitor: Monitor, width: u16, height: u16) -> String {
    drawn(tiny(monitor), width, height)
}

fn drawn_peak(level: f32, clipped: bool) -> String {
    let area = Rect::new(0, 0, 4, 2);
    let mut buffer = Buffer::empty(area);
    Peak {
        level,
        clipped,
        quiet: Color::Blue,
        ink: Color::Green,
        warn: Color::Yellow,
        warn_at: 1.0,
        clip: Color::Red,
    }
    .render(area, &mut buffer);
    rows(&buffer, area)
}

#[test]
fn a_scope_draws_the_wave() {
    let wave: Vec<f32> = (0..32)
        .map(|i| if i % 2 == 0 { 0.9 } else { -0.9 })
        .collect();
    let shown = drawn(with(Monitor::Oscilloscope, &wave, 0.0), 16, 2);
    assert!(shown
        .chars()
        .any(|c| ('\u{2801}'..='\u{28ff}').contains(&c)));
}

#[test]
fn a_spectrum_draws_bars() {
    let amplitudes = vec![1.0; 65];
    let shown = drawn(with(Monitor::Spectrum, &amplitudes, 0.0), 16, 2);
    assert!(shown.contains('█'), "{shown:?}");
}

#[test]
fn peak_is_a_two_cell_bar_up_the_middle() {
    assert_eq!(drawn_peak(1.0, false), " ██ \n ██ ");
    assert_eq!(drawn_peak(0.5, false), "    \n ██ ");
    assert_eq!(drawn_peak(0.25, false), "    \n ▄▄ ");
}

#[test]
fn peak_below_its_floor_is_a_thin_bar_in_the_quiet_color() {
    for level in [0.0, 0.01, f32::NAN] {
        assert_eq!(drawn_peak(level, false), "    \n ▁▁ ", "{level}");
    }
    let area = Rect::new(0, 0, 4, 2);
    let mut buffer = Buffer::empty(area);
    Peak {
        level: 0.0,
        clipped: false,
        quiet: Color::Blue,
        ink: Color::Green,
        warn: Color::Yellow,
        warn_at: 1.0,
        clip: Color::Red,
    }
    .render(area, &mut buffer);
    assert_eq!(buffer[(1, 1)].fg, Color::Blue);
    assert_eq!(buffer[(2, 1)].fg, Color::Blue);
}

#[test]
fn peak_clipped_is_red() {
    let area = Rect::new(0, 0, 2, 1);
    let mut buffer = Buffer::empty(area);
    Peak {
        level: 1.0,
        clipped: true,
        quiet: Color::Blue,
        ink: Color::Green,
        warn: Color::Yellow,
        warn_at: 1.0,
        clip: Color::Red,
    }
    .render(area, &mut buffer);
    assert_eq!(buffer[(0, 0)].fg, Color::Red);
    assert_eq!(buffer[(0, 0)].symbol(), "█");
}

#[test]
fn a_one_cell_area_never_panics() {
    for m in Monitor::ALL {
        drawn_tiny(m, 1, 1);
        drawn_tiny(m, 0, 0);
    }
}

#[test]
fn non_finite_samples_never_panic() {
    let bad = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.5];
    for m in Monitor::ALL {
        for (w, h) in [(1, 1), (16, 2), (40, 4)] {
            drawn(with(m, &bad, f32::NAN), w, h);
            drawn(with(m, &[], f32::INFINITY), w, h);
        }
    }
    // read as silence: the floor bar
    assert_eq!(drawn_peak(f32::NAN, false), "    \n ▁▁ ");
}

#[test]
fn peak_history_draws_the_newest_frame_at_the_right_in_the_clip_color_where_it_clipped() {
    let area = Rect::new(0, 0, 4, 1);
    let mut buffer = Buffer::empty(area);
    let frames: &[(u64, bool)] = &[(100, false), (50, true)];
    Tiny::PeakHistory {
        frames: [frames, &[]],
        ink: Color::Green,
        clip: Color::Red,
        quiet: Color::Blue,
    }
    .render(area, &mut buffer);
    assert_eq!(buffer[(3, 0)].symbol(), "█");
    assert_eq!(buffer[(3, 0)].fg, Color::Green);
    assert_eq!(buffer[(2, 0)].symbol(), "▄");
    assert_eq!(buffer[(2, 0)].fg, Color::Red);
    // no frames yet: clear, with the quiet mark along the bottom
    assert_eq!(buffer[(0, 0)].symbol(), "▁");
    assert_eq!(buffer[(0, 0)].fg, Color::Blue);
    assert_eq!(buffer[(0, 0)].bg, Color::Reset);
}

#[test]
fn peak_history_with_no_rows_leaves_the_row_above_alone() {
    let mut buffer = Buffer::empty(Rect::new(0, 0, 4, 2));
    // a node cut short: no rows under its title
    tiny(Monitor::PeakHistory).render(Rect::new(0, 1, 4, 0), &mut buffer);
    assert!(buffer.content.iter().all(|cell| cell.symbol() == " "));
}
