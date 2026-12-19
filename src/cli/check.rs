use synth::diagnostic::Diagnostic;
use synth::script;
use synth::spec::Severity;
use synth::view::report;

/// What `synth check` found.
pub(super) struct Checked {
    /// the scene's file, as resolved
    pub(super) path: std::path::PathBuf,
    pub(super) report: report::Check,
    /// every warning, each drawn under its line
    pub(super) diagnostics: Vec<Diagnostic>,
    /// whether the scene has nothing to warn about
    pub(super) clean: bool,
}

/// `synth check`: bakes a scene and reports it. What it finds before the
/// scene loads goes in `found`, so a failed load keeps it.
pub(super) fn check(
    path: &std::path::Path,
    rate: u32,
    verbose: bool,
    found: &mut Vec<Diagnostic>,
) -> anyhow::Result<Checked> {
    let config = script::config()?;
    super::ready(config.custom.as_deref())?;
    if let Some(lacking) = script::config_lacking_now()? {
        found.push(synth::log::notice::outdated(&lacking));
    }
    let path = &script::scenes::resolve(path, config.custom.as_deref())?;
    let started = std::time::Instant::now();
    let scene = script::load(path, rate, config.custom.as_deref(), &config)?;
    script::log::loaded(path, started.elapsed());
    let least = match verbose {
        true => Severity::Debug,
        false => Severity::Info,
    };
    Ok(Checked {
        path: path.clone(),
        report: report::Check::new(path, &scene, rate, least),
        diagnostics: synth::diagnostic::scene(&scene),
        clean: scene.clean(),
    })
}
