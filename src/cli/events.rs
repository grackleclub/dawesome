//! What a run of dawesome logs about itself.

use tracing::{info, warn};

use dawesome::release;
use dawesome::spec::Config;

/// [`started`]'s target.
pub(super) const TARGET: &str = "run";

/// A run of `command` began.
pub(super) fn started(command: &str) {
    info!(
        target: TARGET,
        version = release::VERSION,
        command,
        os = std::env::consts::OS,
        arch = std::env::consts::ARCH,
        "started"
    );
}

/// The settings this run took from `settings.lua`, each field named by its
/// path there; `scene` as given on the command line.
pub(super) fn settings(config: &Config, scene: Option<&std::path::Path>) {
    let (tuner_low, tuner_high) = config.tui.monitor_tuner_range;
    let keyboard = &config.defaults.keyboard;
    info!(
        target: TARGET,
        home = config.custom.as_ref().map(|home| home.display().to_string()),
        scene = scene.map(|scene| scene.display().to_string()),
        buffer.size = config.buffer.size.unwrap_or(0),
        buffer.fixed = config.buffer.fixed,
        buffer.max = config.buffer.max,
        buffer.fallback_factor = config.buffer.factor,
        input.queue = config.queue,
        input.keyboard.gate_default = keyboard.gate,
        input.keyboard.autorepeat_threshold_default = keyboard.autorepeat_threshold,
        input.keyboard.doubletap_threshold_default = keyboard.doubletap_threshold,
        index_poll = ms(config.index_poll),
        tui.poll = ms(config.tui.poll),
        tui.source.tee = ms(config.tui.source_tee),
        tui.spectrum.size = config.tui.spectrum_size,
        tui.keyboard.notes = config.tui.keyboard_notes,
        tui.monitor.tuner_interval = ms(config.tui.monitor_tuner_interval),
        tui.monitor.tuner_low = tuner_low,
        tui.monitor.tuner_high = tuner_high,
        tui.diagnostics.visible = config.tui.diagnostics_visible,
        log.level = config.log.level.name(),
        "settings"
    );
}

fn ms(duration: std::time::Duration) -> f64 {
    duration.as_micros() as f64 / 1000.0
}

/// `dawesome check` finished with the scene at `path`, pass or fail, finding
/// `errors` and `warnings` in `took`.
pub(super) fn checked(
    path: &std::path::Path,
    errors: usize,
    warnings: usize,
    took: std::time::Duration,
) {
    info!(
        target: "check",
        path = %path.display(),
        errors,
        warnings,
        check_ms = took.as_micros() as f64 / 1000.0,
        "checked"
    );
}

/// `dawesome log --show` could not start `program`.
pub(super) fn show_failed(program: &str, error: &std::io::Error) {
    warn!(target: "log", program, error = %error, "show failed");
}

#[cfg(test)]
mod tests;
