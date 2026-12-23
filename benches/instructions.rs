//! Instructions for one audio callback, counted by Callgrind under Valgrind:
//! the cases `render.rs` times, but a count does not drift with the
//! machine's clock or load, so runs on different days, or on CI runners,
//! compare. Setup (loading the scene, the warm-up) is not counted.
//!
//! Valgrind runs on Linux; elsewhere this bench is an empty program, so
//! clippy can still build every target.

#[cfg(target_os = "linux")]
use std::hint::black_box;

#[cfg(target_os = "linux")]
use dawesome::audio::{bench::fill, Player, Tee};
#[cfg(target_os = "linux")]
use gungraun::prelude::*;

#[cfg(target_os = "linux")]
#[path = "support/sustain.rs"]
mod sustain;

#[cfg(target_os = "linux")]
use sustain::{buffer, effected, live, player, tapped, Keys, CHANNELS};

#[cfg(target_os = "linux")]
fn dry(voices: usize) -> (Player, Vec<f32>) {
    (player(voices, false), buffer())
}

#[cfg(target_os = "linux")]
fn filtered(voices: usize) -> (Player, Vec<f32>) {
    (player(voices, true), buffer())
}

#[cfg(target_os = "linux")]
fn lua_svf(voices: usize) -> (Player, Vec<f32>) {
    (effected(voices, "svf"), buffer())
}

#[cfg(target_os = "linux")]
fn lua_reverb(voices: usize) -> (Player, Vec<f32>) {
    (effected(voices, "reverb"), buffer())
}

// The step's events wait in the ring for the counted callback. Dropping the
// keys leaves them there: a ring's reader still reads what was pushed.
#[cfg(target_os = "linux")]
fn live_step(voices: usize) -> (Player, Vec<f32>) {
    let (player, mut keys) = live(voices);
    keys.step();
    (player, buffer())
}

// The tees are kept so their rings stay open for the counted callback.
#[cfg(target_os = "linux")]
fn tapped_step(voices: usize) -> (Player, Vec<f32>, Keys, Vec<Tee>) {
    let (player, mut keys, tees) = tapped(voices);
    keys.step();
    (player, buffer(), keys, tees)
}

#[cfg(target_os = "linux")]
#[library_benchmark]
#[bench::tapped_1(args = (1), setup = tapped_step)]
#[bench::tapped_8(args = (8), setup = tapped_step)]
#[bench::tapped_32(args = (32), setup = tapped_step)]
fn tapped_callback(
    (mut player, mut out, keys, tees): (Player, Vec<f32>, Keys, Vec<Tee>),
) -> (u32, Keys, Vec<Tee>) {
    let frames = black_box(fill(black_box(&mut out), CHANNELS, &mut player));
    (frames, keys, tees)
}

#[cfg(target_os = "linux")]
#[library_benchmark]
#[bench::dry_1(args = (1), setup = dry)]
#[bench::dry_8(args = (8), setup = dry)]
#[bench::dry_32(args = (32), setup = dry)]
#[bench::filtered_1(args = (1), setup = filtered)]
#[bench::filtered_8(args = (8), setup = filtered)]
#[bench::filtered_32(args = (32), setup = filtered)]
#[bench::live_1(args = (1), setup = live_step)]
#[bench::live_8(args = (8), setup = live_step)]
#[bench::live_32(args = (32), setup = live_step)]
#[bench::lua_svf_1(args = (1), setup = lua_svf)]
#[bench::lua_reverb_1(args = (1), setup = lua_reverb)]
fn callback((mut player, mut out): (Player, Vec<f32>)) -> u32 {
    black_box(fill(black_box(&mut out), CHANNELS, &mut player))
}

#[cfg(target_os = "linux")]
library_benchmark_group!(name = render, benchmarks = [callback, tapped_callback]);

#[cfg(target_os = "linux")]
main!(library_benchmark_groups = render);

#[cfg(not(target_os = "linux"))]
fn main() {}
