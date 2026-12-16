use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tracing::info;

use synth::{audio, output, script};

/// `synth play`: plays the scene at `path`, or one named in the home
/// folder's scenes/, through the default output.
pub(super) fn run(path: &Path) -> anyhow::Result<()> {
    let config = script::config()?;
    super::ready(config.custom.as_deref())?;
    let path = script::scenes::resolve(path, config.custom.as_deref())?;
    play(&path, &config)
}

fn play(path: &std::path::Path, config: &synth::spec::Config) -> anyhow::Result<()> {
    let output = output::audio::open(config.buffer.size)?;
    let sample_rate = output.sample_rate;

    let scene = script::load(
        path,
        sample_rate,
        config.custom.as_deref(),
        config.instruments_warn,
    )?;
    if scene.timeline.events.is_empty() {
        anyhow::bail!(
            "{} has no notes to play: play it by hand with `synth tui {}`, \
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
    let seconds = player.total_samples() as f64 / sample_rate as f64;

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
    )?;

    // the device event already gave the rate and channels
    info!(
        target: "play",
        events = notes,
        length_ms = seconds * 1000.0,
        "playing"
    );
    std::thread::sleep(Duration::from_secs_f64(seconds) + Duration::from_millis(300));

    faults.drain();

    // structured fields rather than a preformatted string, so the log is
    // queryable per counter; stderr shows the same event
    let snap = stats.snapshot();
    info!(
        target: "output.audio",
        device = output.name,
        frames = snap.frames,
        clipped = snap.clipped,
        non_finite = snap.non_finite,
        overruns = snap.overruns,
        input_overruns = snap.input_overruns,
        errors = snap.errors,
        stalls = snap.stalls,
        dropped = snap.dropped,
        peak = snap.peak,
        budget_ms = f64::from(snap.budget_us) / 1000.0,
        callback_max_ms = f64::from(snap.callback_us_max) / 1000.0,
        buffer = snap.buffer_frames,
        output_ms = f64::from(snap.output_us) / 1000.0,
        load = snap.load,
        "played",
    );
    Ok(())
}
