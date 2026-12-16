use synth::script;
use synth::view::report;

/// `synth doctor`: the environment, MIDI, settings, and missing stock
/// files. A settings.lua that does not load is the error it is.
pub(super) fn doctor() -> anyhow::Result<report::Doctor> {
    let environment = report::Environment::now(super::gating());
    for warning in environment.warnings() {
        tracing::warn!(name: synth::log::CLI, target: "doctor", "{warning}");
    }
    let config_path = script::settings_path()?;
    let config = script::config()?;
    // a folder synth has written to gets a current index; none is made
    if let Some(home) = config.custom.as_deref().filter(|home| home.is_dir()) {
        script::home::refresh(home)?;
    }
    Ok(report::Doctor {
        environment,
        midi: report::Midi::now(),
        config: report::ConfigReport::new(config_path.as_deref(), &config),
        missing: config
            .custom
            .as_deref()
            .map(script::home::missing)
            .unwrap_or_default()
            .into_iter()
            .map(report::MissingStock::new)
            .collect(),
    })
}
