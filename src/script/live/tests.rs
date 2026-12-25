use std::f32::consts::SQRT_2;
use std::path::Path;
use std::time::{Duration, Instant};

use super::*;
use crate::audio::fx::Svf;
use crate::spec::{Filter, Kind};

const RATE: f32 = 48_000.0;
const FRAMES: usize = 512;
/// far beyond what a test's calls take
const ROOMY: Duration = Duration::from_secs(5);
/// louder than full scale, which the faulty effects wait for
const LOUD: f32 = 3.0;

/// The Lua in `tests/lua/live/{name}.lua`.
fn source(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/lua/live")
        .join(format!("{name}.lua"));
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn live(name: &str) -> Live {
    let mut live = Live::build(&source(name), name, RATE).unwrap();
    live.arm(ROOMY);
    live
}

/// Full-scale noise, the same on every run.
fn noise(len: usize) -> Vec<f32> {
    let mut seed = 0x9E37_79B9_u32;
    (0..len)
        .map(|_| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as f32 / u32::MAX as f32 * 2.0 - 1.0
        })
        .collect()
}

#[test]
fn an_effect_moves_to_another_thread() {
    let mut svf = live("svf");
    let y = std::thread::spawn(move || svf.next(0.5)).join().unwrap();
    assert!(y.is_ok());
}

// Lua computes in f64 with the real `tan`, the engine in f32 with an
// approximate one, so the two agree closely, not exactly
#[test]
fn the_lua_svf_follows_the_rust_one() {
    let mut lua = live("svf");
    let mut rust = Svf::new(
        Filter {
            kind: Kind::Lowpass,
            cutoff: 1000.0,
            damping: SQRT_2,
            root: 1.0,
            cutoff_mod: None,
            glide: Duration::ZERO,
        },
        RATE,
    );
    let apart = noise(4 * FRAMES)
        .into_iter()
        .map(|x| (lua.next(x).unwrap() - rust.next(x)).abs())
        .fold(0.0, f32::max);
    assert!(apart < 1e-3, "{apart}");
}

#[test]
fn a_reverb_rings_after_its_input_stops() {
    let mut reverb = live("reverb");
    assert!(reverb.next(1.0).is_ok());
    // past the longest comb
    let tail: Vec<f32> = (0..4000).map(|_| reverb.next(0.0).unwrap()).collect();
    assert!(tail[2000..].iter().any(|y| y.abs() > 1e-6));
}

#[test]
fn clean_calls_never_allocate() {
    let input = noise(FRAMES);
    for name in ["svf", "reverb"] {
        let mut effect = live(name);
        let info = allocation_counter::measure(|| {
            for _ in 0..8 {
                effect.arm(ROOMY);
                for &x in &input {
                    effect.next(x).unwrap();
                }
            }
        });
        assert_eq!(info.count_total, 0, "{name}");
    }
}

#[test]
fn a_call_that_never_returns_is_cut_at_its_budget() {
    let mut spin = live("spin");
    assert_eq!(spin.next(0.5), Ok(0.5));
    spin.arm(Duration::from_millis(2));
    let start = Instant::now();
    assert_eq!(spin.next(LOUD), Err(Stopped::OverBudget));
    assert!(start.elapsed() < Duration::from_secs(1));
}

#[test]
fn an_allocation_is_refused() {
    let mut leak = live("leak");
    assert_eq!(leak.next(0.5), Ok(0.5));
    assert_eq!(leak.next(LOUD), Err(Stopped::Raised));
}

#[test]
fn an_error_is_a_fault() {
    let mut raise = live("raise");
    assert_eq!(raise.next(0.5), Ok(0.5));
    assert_eq!(raise.next(LOUD), Err(Stopped::Raised));
}

#[test]
fn a_missing_sample_is_a_fault() {
    let mut silent = live("silent");
    assert_eq!(silent.next(0.5), Ok(0.5));
    assert_eq!(silent.next(LOUD), Err(Stopped::NotANumber));
}

#[test]
fn a_nan_is_a_fault() {
    let mut nan = live("nan");
    assert_eq!(nan.next(0.5), Ok(0.5));
    assert_eq!(nan.next(LOUD), Err(Stopped::NonFinite));
}

#[test]
fn a_faulted_effect_is_never_called_again() {
    let mut raise = live("raise");
    assert_eq!(raise.next(LOUD), Err(Stopped::Raised));
    assert_eq!(raise.next(0.5), Err(Stopped::Raised));
}

#[test]
fn setup_that_never_ends_fails_to_build() {
    let built = Live::build_within(&source("hang"), "hang", RATE, Duration::from_millis(20));
    assert!(matches!(built, Err(BuildError::Slow)));
}

#[test]
fn a_file_that_returns_no_effect_fails_to_build() {
    let built = Live::build(&source("bare"), "bare", RATE);
    assert!(matches!(built, Err(BuildError::Lua(_))));
}

#[test]
fn pcall_and_string_methods_are_out_of_reach() {
    for name in ["catch", "text"] {
        let built = Live::build(&source(name), name, RATE);
        assert!(matches!(built, Err(BuildError::Lua(_))), "{name}");
    }
}
