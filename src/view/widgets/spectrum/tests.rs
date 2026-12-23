use super::*;

const SIZE: usize = 4096;
const FLOOR_DB: f32 = -60.0;

fn bins(loud: &[usize]) -> Vec<f32> {
    let mut amplitudes = alloc::vec![0.0; SIZE / 2 + 1];
    for &bin in loud {
        amplitudes[bin] = 1.0;
    }
    amplitudes
}

#[track_caller]
fn near(got: f32, want: f32) {
    assert!((got - want).abs() < 1e-5, "got {got}, want {want}");
}

#[test]
fn full_scale_is_the_top_and_the_floor_the_bottom() {
    near(scale(1.0, FLOOR_DB), 1.0);
    near(scale(0.1, FLOOR_DB), 2.0 / 3.0);
    assert_eq!(scale(0.0001, FLOOR_DB), 0.0);
    assert_eq!(scale(0.0, FLOOR_DB), 0.0);
}

#[test]
fn silence_reads_empty() {
    let columns = columns(&bins(&[]), 80, FLOOR_DB);
    assert!(columns.iter().all(|&column| column == 0.0), "{columns:?}");
}

#[test]
fn the_axis_is_logarithmic() {
    // one bin is 2^0 and nyquist 2^11, so each of 11 columns is an octave
    let width = 11;
    for octave in 0..width {
        let bin = (2f32.powi(octave as i32) * 1.4).round() as usize;
        let columns = columns(&bins(&[bin]), width, FLOOR_DB);
        let loudest = columns
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(column, _)| column);
        assert_eq!(loudest, Some(octave), "bin {bin}: {columns:?}");
    }
}

#[test]
fn the_last_column_reaches_nyquist() {
    let columns = columns(&bins(&[SIZE / 2]), 40, FLOOR_DB);
    assert_eq!(columns.last(), Some(&1.0));
}

#[test]
fn every_column_draws_when_columns_outnumber_low_bins() {
    let columns = columns(&[1.0; SIZE / 2 + 1], 400, FLOOR_DB);
    assert!(columns.iter().all(|&column| column == 1.0), "{columns:?}");
}

const BARS: Color = Color::Indexed(33);
const FLOOR: Color = Color::Indexed(44);

fn drawn(amplitudes: &[f32]) -> Buffer {
    let area = Rect::new(3, 2, 20, 4);
    let mut buffer = Buffer::empty(area);
    Spectrum {
        amplitudes,
        floor_db: FLOOR_DB,
        bars: BARS,
        floor: FLOOR,
    }
    .render(area, &mut buffer);
    buffer
}

/// Each cell of `row` as (symbol, color).
fn row(buffer: &Buffer, y: u16) -> Vec<(String, Color)> {
    let area = buffer.area;
    (area.x..area.right())
        .map(|x| (buffer[(x, y)].symbol().to_string(), buffer[(x, y)].fg))
        .collect()
}

#[test]
fn a_loud_bin_draws_a_full_bar_and_floor_marks_elsewhere() {
    let buffer = drawn(&bins(&[SIZE / 2]));
    let area = buffer.area;
    let last = area.right() - 1;
    for y in area.y..area.bottom() {
        assert_eq!(buffer[(last, y)].symbol(), "█", "{y}");
        assert_eq!(buffer[(last, y)].fg, BARS, "{y}");
    }
    let bottom = row(&buffer, area.bottom() - 1);
    let width = usize::from(area.width);
    assert_eq!(
        bottom[..width - 1],
        vec![("▁".to_string(), FLOOR); width - 1][..]
    );
    for y in area.y..area.bottom() - 1 {
        assert!(
            row(&buffer, y)[..width - 1].iter().all(|(s, _)| s == " "),
            "{y}"
        );
    }
}

#[test]
fn silence_draws_the_floor_mark_across_the_bottom_row() {
    for amplitudes in [bins(&[]), Vec::new()] {
        let buffer = drawn(&amplitudes);
        let area = buffer.area;
        let width = usize::from(area.width);
        assert_eq!(
            row(&buffer, area.bottom() - 1),
            vec![("▁".to_string(), FLOOR); width]
        );
        for y in area.y..area.bottom() - 1 {
            assert!(row(&buffer, y).iter().all(|(s, _)| s == " "), "{y}");
        }
    }
}

#[test]
fn its_float_functions_track_std() {
    for i in -2000..=2000 {
        let x = i as f32 / 100.0;
        assert!((exp2(x) - x.exp2()).abs() <= 1e-4 * x.exp2(), "exp2({x})");
        assert_eq!(ceil(x / 7.0), (x / 7.0).ceil(), "ceil({x})");
    }
    for i in 1..=4000 {
        let x = i as f32 / 100.0;
        for x in [x, x * 1e-4, x * 1e4] {
            assert!((log2(x) - x.log2()).abs() <= 1e-5, "log2({x})");
        }
    }
}
