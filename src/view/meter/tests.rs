use super::{decade_label, decades, ms_scale, Meter, PeakHistory, STEPS};
use std::time::Duration;

const FLOOR_DB: f32 = -60.0;
const FALL: Duration = Duration::from_millis(280);

fn scale(amplitude: f32) -> f32 {
    super::scale(amplitude, FLOOR_DB)
}

/// A scale position back to dB.
fn db(scaled: f32) -> f32 {
    FLOOR_DB + scaled * -FLOOR_DB
}

fn meter() -> Meter {
    Meter::new(FALL)
}

const FRAME: Duration = Duration::from_millis(16);

#[test]
fn each_decade_takes_an_equal_share_of_the_ms_scale() {
    let at = |ms| ms_scale(ms, 0.01, 100.0);
    assert_eq!(at(0.01), 0.0);
    assert!((at(0.1) - 0.25).abs() < 1e-6);
    assert!((at(1.0) - 0.5).abs() < 1e-6);
    assert!((at(10.0) - 0.75).abs() < 1e-6);
    assert_eq!(at(100.0), 1.0);
}

#[test]
fn decades_span_the_scale() {
    assert_eq!(decades(0.01, 100.0), [0.01, 0.1, 1.0, 10.0, 100.0]);
    assert_eq!(decades(0.05, 30.0), [0.1, 1.0, 10.0]);
    assert_eq!(decades(2.0, 3.0), Vec::<f32>::new());
}

#[test]
fn decades_label_with_the_decimals_they_need() {
    let labels: Vec<String> = decades(0.001, 1000.0)
        .into_iter()
        .map(decade_label)
        .collect();
    assert_eq!(labels, ["0.001", "0.01", "0.1", "1", "10", "100", "1000"]);
}

#[test]
fn the_ms_scale_clamps_at_both_ends() {
    assert_eq!(ms_scale(0.0, 0.01, 100.0), 0.0);
    assert_eq!(ms_scale(-1.0, 0.01, 100.0), 0.0);
    assert_eq!(ms_scale(1000.0, 0.01, 100.0), 1.0);
}

#[test]
fn full_scale_is_zero_db() {
    assert_eq!(scale(1.0), 1.0);
    assert_eq!(db(1.0), 0.0);
}

#[test]
fn silence_sits_on_the_floor() {
    assert_eq!(scale(0.0), 0.0);
    assert_eq!(db(0.0), FLOOR_DB);
}

#[test]
fn halving_amplitude_drops_about_six_db() {
    let six = db(scale(0.5));
    assert!((six + 6.02).abs() < 0.01, "0.5 amplitude read {six} dB");
}

#[test]
fn scale_clamps_below_the_floor() {
    assert_eq!(scale(0.0001), 0.0);
}

#[test]
fn a_clipped_frame_is_marked() {
    let mut history = PeakHistory::default();
    for clipped in [false, true, false] {
        history.push(0.0, clipped);
    }
    let marks: Vec<bool> = history.history().map(|(_, clipped)| clipped).collect();
    assert_eq!(marks, vec![false, true, false]);
}

#[test]
fn level_quantises_to_the_fixed_ceiling() {
    let mut history = PeakHistory::default();
    history.push(1.0, false);
    history.push(0.5, false);
    history.push(0.0, false);
    let heights: Vec<u64> = history.history().map(|(level, _)| level).collect();
    assert_eq!(heights, vec![0, STEPS / 2, STEPS]);
}

#[test]
fn peak_history_is_bounded() {
    let mut history = PeakHistory::default();
    for _ in 0..super::HISTORY * 2 {
        history.push(0.5, false);
    }
    assert_eq!(history.history().count(), super::HISTORY);
}

#[test]
fn attack_is_instant() {
    let mut meter = meter();
    meter.update(1.0, FRAME);
    assert_eq!(meter.level(), 1.0);
}

// durations come from the constants, so retuning the feel of the meter
// in settings.lua cannot turn these into failures

#[test]
fn level_falls_across_the_fall_time() {
    let mut meter = meter();
    meter.update(1.0, FRAME);
    meter.update(0.0, FALL / 2);

    // half the fall time, so half the scale
    assert!((meter.level() - 0.5).abs() < 0.01, "{}", meter.level());
}

#[test]
fn a_reading_above_full_scale_is_clamped() {
    let mut meter = meter();
    meter.update(1.5, FRAME);
    assert_eq!(meter.level(), 1.0);
}
