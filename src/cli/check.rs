use synth::spec::Severity;
use synth::view::report;
use synth::{script, view};

/// What `synth check` found.
pub(super) struct Checked {
    pub(super) report: report::Check,
    /// the warnings drawn under their lines, or empty
    pub(super) warnings: String,
    /// whether the scene has nothing to warn about
    pub(super) clean: bool,
}

/// `synth check`: bakes a scene and reports it.
pub(super) fn check(path: &std::path::Path, rate: u32, verbose: bool) -> anyhow::Result<Checked> {
    let config = script::config()?;
    super::ready(config.custom.as_deref())?;
    if script::config_outdated()? {
        synth::log::notice::check_outdated();
    }
    let path = &script::scenes::resolve(path, config.custom.as_deref())?;
    let started = std::time::Instant::now();
    let scene = script::load(
        path,
        rate,
        config.custom.as_deref(),
        config.instruments_warn,
    )?;
    script::log::loaded(path, started.elapsed());
    let least = match verbose {
        true => Severity::Debug,
        false => Severity::Info,
    };
    Ok(Checked {
        report: report::Check::new(path, &scene, rate, least),
        warnings: view::diagnostics::draw(
            &synth::diagnostic::scene(&scene),
            view::diagnostics::color(),
        ),
        clean: scene.clean(),
    })
}
