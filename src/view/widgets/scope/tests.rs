use super::*;

fn sine(hz: f32, sample_rate: f32, phase: f32, len: usize) -> Vec<f32> {
    (0..len)
        .map(|i| (std::f32::consts::TAU * (hz * i as f32 / sample_rate + phase)).sin())
        .collect()
}

#[test]
fn the_window_starts_on_a_rising_zero_crossing() {
    let samples = sine(100.0, 4800.0, 0.3, 400);
    let shown = window(&samples, 96);
    assert_eq!(shown.len(), 96);
    assert!(shown[0] >= 0.0 && shown[0] < 0.2, "{}", shown[0]);
    assert!(shown[1] > shown[0]);
}

#[test]
fn the_window_holds_still_whatever_the_phase_read_at() {
    let first = window(&sine(100.0, 4800.0, 0.1, 400), 96).to_vec();
    for phase in [0.2, 0.45, 0.7, 0.95] {
        let next = window(&sine(100.0, 4800.0, phase, 400), 96).to_vec();
        for (a, b) in first.iter().zip(&next) {
            assert!((a - b).abs() < 0.15, "{a} {b} at phase {phase}");
        }
    }
}

#[test]
fn a_wave_with_no_crossing_shows_its_newest_samples() {
    let samples: Vec<f32> = (0..10).map(|i| i as f32).collect();
    assert_eq!(window(&samples, 3), &[7.0, 8.0, 9.0]);
    assert_eq!(window(&samples, 20).len(), 10);
}

fn top_row(wave: &[f32]) -> String {
    let area = Rect::new(0, 0, 24, 16);
    let mut buffer = Buffer::empty(area);
    Oscilloscope {
        wave,
        trace: Color::Green,
        grid: Color::DarkGray,
    }
    .render(area, &mut buffer);
    (0..area.width)
        .map(|x| buffer[(x, 0)].symbol().to_string())
        .collect()
}

#[test]
fn clipping_draws_a_flat_top() {
    let sine = |gain: f32| -> Vec<f32> {
        (0..96)
            .map(|i| (gain * (std::f32::consts::TAU * i as f32 / 96.0).sin()).clamp(-1.0, 1.0))
            .collect()
    };
    let lit = |row: String| row.chars().filter(|c| *c != ' ' && *c != '⠀').count();
    let (clean, clipped) = (top_row(&sine(1.0)), top_row(&sine(4.0)));
    assert!(lit(clipped) > 2 * lit(clean));
}

#[test]
fn the_window_spans_the_configured_cycles() {
    let mut scope = Scope::new(3.0);
    scope.tune(Some(100.0));
    let history = sine(100.0, 4800.0, 0.0, 400);
    assert_eq!(scope.window(&history, 4800.0).len(), 144);
}

#[test]
fn a_lifted_key_keeps_the_last_pitch() {
    let mut scope = Scope::new(2.0);
    assert!(scope.window(&[0.0; 16], 48_000.0).is_empty());
    scope.tune(Some(440.0));
    scope.tune(None);
    assert_eq!(scope.hz, Some(440.0));
}

/// A segment between every two samples, as the scope drew before reducing.
fn every_sample(wave: &[f32], area: Rect) -> Buffer {
    let mut buffer = Buffer::empty(area);
    let span = wave.len().saturating_sub(1).max(1) as f64;
    Canvas::default()
        .marker(Marker::Braille)
        .x_bounds([0.0, span])
        .y_bounds([-1.0, 1.0])
        .paint(|ctx| {
            ctx.draw(&Segment::new(0.0, 0.0, span, 0.0, Color::DarkGray));
            ctx.layer();
            for (x, pair) in wave.windows(2).enumerate() {
                ctx.draw(&Segment::new(
                    x as f64,
                    f64::from(pair[0]),
                    x as f64 + 1.0,
                    f64::from(pair[1]),
                    Color::Green,
                ));
            }
        })
        .render(area, &mut buffer);
    buffer
}

#[test]
fn reducing_to_each_dot_column_draws_the_same_picture() {
    let rate = 48_000.0;
    // two cycles of each, as the scope windows them
    let low = sine(55.0, rate, 0.0, (2.0 * rate / 55.0) as usize);
    let high = sine(2_000.0, rate, 0.0, (2.0 * rate / 2_000.0) as usize);
    let hot: Vec<f32> = sine(110.0, rate, 0.1, 873)
        .iter()
        .map(|s| 1.6 * s)
        .collect();
    let silence = vec![0.0; 1745];
    let waves: [(&str, &[f32]); 5] = [
        ("low", &low),
        ("high", &high),
        ("hot", &hot),
        ("silence", &silence),
        ("one", &[0.5]),
    ];
    for (name, wave) in waves {
        for (w, h) in [(18, 2), (24, 16), (60, 6), (1, 1), (200, 3)] {
            let area = Rect::new(2, 1, w, h);
            let mut buffer = Buffer::empty(area);
            Oscilloscope {
                wave,
                trace: Color::Green,
                grid: Color::DarkGray,
            }
            .render(area, &mut buffer);
            assert_eq!(buffer, every_sample(wave, area), "{name} {w}x{h}");
        }
    }
}

/// Each cell's color across `row`, blank cells as `None`.
fn row_colors(buffer: &Buffer, row: u16) -> Vec<Option<Color>> {
    let area = buffer.area;
    (area.x..area.right())
        .map(|x| {
            let cell = &buffer[(x, row)];
            (cell.symbol() != " " && cell.symbol() != "⠀").then_some(cell.fg)
        })
        .collect()
}

#[test]
fn an_empty_window_draws_a_full_width_flat_trace_in_its_color() {
    let trace = Color::Indexed(33);
    let grid = Color::Indexed(44);
    for (w, h) in [(24, 4), (60, 6), (1, 1)] {
        let area = Rect::new(2, 1, w, h);
        let mut buffer = Buffer::empty(area);
        Oscilloscope {
            wave: &[],
            trace,
            grid,
        }
        .render(area, &mut buffer);
        let lit: Vec<u16> = (area.y..area.bottom())
            .filter(|&y| row_colors(&buffer, y).iter().any(Option::is_some))
            .collect();
        assert_eq!(lit.len(), 1, "{w}x{h}");
        assert_eq!(
            row_colors(&buffer, lit[0]),
            vec![Some(trace); usize::from(w)],
            "{w}x{h}"
        );
    }
}

#[test]
fn the_zero_line_spans_the_full_width_for_any_sample_count() {
    let grid = Color::Indexed(44);
    for len in [1, 2, 7, 300] {
        let area = Rect::new(0, 0, 30, 5);
        let mut buffer = Buffer::empty(area);
        // samples off the zero line, so the grid shows wherever it is drawn
        let wave = vec![0.9; len];
        Oscilloscope {
            wave: &wave,
            trace: Color::Indexed(33),
            grid,
        }
        .render(area, &mut buffer);
        let full = (0..area.height).any(|y| row_colors(&buffer, y) == vec![Some(grid); 30]);
        assert!(full, "{len}");
    }
}
