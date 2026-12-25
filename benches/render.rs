//! Time for one audio callback: `fill` for 1, 8, and 32 voices, sustaining
//! with and without the scene's filter, and live with a note released and
//! one started each callback, and through a Lua effect. Throughput is in frames, so criterion's
//! elements per second is frames per second. Time drifts with the
//! machine's clock and load; `instructions.rs` counts the same work.

use std::hint::black_box;

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use dawesome::audio::bench::fill;

#[path = "support/sustain.rs"]
mod sustain;

use sustain::{buffer, drain, effected, live, player, tapped, CHANNELS, FRAMES};

fn callback(c: &mut Criterion) {
    let mut group = c.benchmark_group("callback");
    group.throughput(Throughput::Elements(FRAMES as u64));
    for filtered in [false, true] {
        let name = if filtered { "filtered" } else { "dry" };
        for voices in [1, 8, 32] {
            let mut player = player(voices, filtered);
            let mut out = buffer();
            group.bench_function(BenchmarkId::new(name, voices), |b| {
                b.iter(|| fill(black_box(&mut out), CHANNELS, &mut player));
            });
        }
    }
    // one voice: an effect on the sum costs the same under any chord
    for name in ["svf", "reverb"] {
        let mut player = effected(1, name);
        let mut out = buffer();
        group.bench_function(BenchmarkId::new(format!("lua_{name}"), 1), |b| {
            b.iter(|| fill(black_box(&mut out), CHANNELS, &mut player));
        });
    }
    // the two pushes are timed too: a few nanoseconds against a callback's
    // microseconds, where batching them outside the timing would fill the
    // ring before the callbacks that read it
    for voices in [1, 8, 32] {
        let (mut player, mut keys) = live(voices);
        let mut out = buffer();
        group.bench_function(BenchmarkId::new("live", voices), |b| {
            b.iter(|| {
                keys.step();
                fill(black_box(&mut out), CHANNELS, &mut player)
            });
        });
    }
    // the TUI's path, drained each callback
    for voices in [1, 8, 32] {
        let (mut player, mut keys, mut tees) = tapped(voices);
        let mut out = buffer();
        group.bench_function(BenchmarkId::new("tapped", voices), |b| {
            b.iter(|| {
                keys.step();
                let frames = fill(black_box(&mut out), CHANNELS, &mut player);
                drain(&mut tees);
                frames
            });
        });
    }
    group.finish();
}

criterion_group!(benches, callback);
criterion_main!(benches);
