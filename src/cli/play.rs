use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use dawesome::{audio, output, script};

/// `dawesome play`: plays the scene at `path`, or one named in the home
/// folder's scene/, through the default output.
pub(super) fn run(path: &Path, buffer: Option<u32>) -> anyhow::Result<()> {
    let config = super::config(buffer)?;
    super::ready(config.custom.as_deref())?;
    let path = script::scenes::resolve(path, config.custom.as_deref())?;
    play(&path, &config)
}

fn play(path: &std::path::Path, config: &dawesome::spec::Config) -> anyhow::Result<()> {
    let output = output::audio::open(config.buffer.size, config.buffer.origin)?;
    let sample_rate = output.sample_rate;

    let started = Instant::now();
    let scene = script::load(path, sample_rate, config.custom.as_deref(), config)?;
    script::log::loaded(path, started.elapsed());
    dawesome::diagnostic::report(&dawesome::diagnostic::scene(&scene));
    if scene.timeline.events.is_empty() {
        anyhow::bail!(
            "{} has no notes to play: play it by hand with `dawesome tui {}`, \
             or give its scene a sequence in `play`",
            path.display(),
            path.display(),
        );
    }
    let notes = scene.timeline.events.len();
    let player = audio::Player::new(
        audio::Feed::Timeline(scene.timeline),
        scene.freqs,
        sample_rate as f32,
    )
    .with_filter(scene.filter);
    let length = Duration::from_secs_f64(player.total_samples() as f64 / sample_rate as f64);

    let stats = Arc::new(audio::Stats::default());
    let mut faults = audio::Faults::new(config.tui.faults);
    let _stream = output::audio::stream(
        &output,
        player,
        Arc::clone(&stats),
        None,
        &mut faults,
        None,
        config.watchdog,
        config.buffer.clone(),
        config.linux.realtime,
    )?;

    // the device event already gave the rate and channels
    dawesome::log::notice::playing(notes, length);
    let run = watch(
        &stats,
        &mut faults,
        &output.name,
        length + Duration::from_millis(300),
        config.log.stream,
    );
    dawesome::diagnostic::report(&dawesome::diagnostic::played(&run));
    Ok(())
}

/// Logs a stream event for `device` each `every` and a last one at the end
/// of `length`, draining `faults` with each, and returns the whole run.
fn watch(
    stats: &audio::Stats,
    faults: &mut audio::Faults,
    device: &str,
    length: Duration,
    every: Duration,
) -> audio::Snapshot {
    let end = Instant::now() + length;
    let mut window = audio::Window::new(Instant::now());
    let mut run = audio::Snapshot::default();
    loop {
        let wake = window.ends(every).min(end);
        std::thread::sleep(wake.saturating_duration_since(Instant::now()));
        let snap = stats.snapshot();
        window.saw(&snap);
        run.merge(&snap);
        faults.drain();
        let now = Instant::now();
        let last = now >= end;
        if last || window.due(now, every) {
            let (span, readings) = window.close(now);
            audio::events::stream(device, span, &readings);
        }
        if last {
            return run;
        }
    }
}
