//! A preset checked on its own: `instrument/lead.lua` loads, must
//! return an instrument, and bakes in a scene that plays it.

use mlua::Value;

use super::{sandbox, structure, At, Error, ErrorKind};
use crate::spec::{DiagnosticKind, Scene};

const LUA_CHECK: &str = include_str!("../../lua/check.lua");

/// The chunk name of the scene a preset bakes in, as places name it.
const CHECK: &str = "daw.check";

/// The preset `name` holding `source`, from `folder`, baked as that
/// folder's presets are used.
pub(super) fn scene(
    lua: &mlua::Lua,
    source: &str,
    name: &str,
    folder: &'static str,
    sample_rate: u32,
    custom: Option<&std::path::Path>,
    config: &crate::spec::Config,
) -> Result<Scene, Error> {
    let path = std::path::Path::new(name);
    // `wave/saw/init.lua` is `daw.wave.saw`
    let file = match path.file_stem() {
        Some(stem) if stem == "init" => path.parent().and_then(std::path::Path::file_name),
        stem => stem,
    };
    let stem = file.unwrap_or_default().to_string_lossy();
    let module = format!("{folder}.{stem}");
    let value: Value = super::wrapped(lua, &module, path, source.to_string())?
        .call(())
        .map_err(Error::from)?;
    let expected = expected(folder);
    let got = match &value {
        Value::Table(table) => structure::kind(table)?.unwrap_or_else(|| "table".to_string()),
        other => other.type_name().to_string(),
    };
    // an effect is a filter or a Lua one
    let fits = got == expected || (folder == "effect" && got == "dsp");
    if !fits {
        return Err(Error::from(ErrorKind::FileKind {
            folder,
            expected,
            got,
        })
        .made_at(Some(name)));
    }
    let wrapper: Value = sandbox::chunk(lua, LUA_CHECK, CHECK)?
        .call((folder, value, stem.as_ref()))
        .map_err(Error::from)?;
    let mut scene = super::baked(lua, wrapper, name, sample_rate, custom, config)?;
    // the input is only there to bake the preset
    scene.diagnostics.retain(|d| {
        !matches!(
            d.kind,
            DiagnosticKind::KeyboardUnconnected | DiagnosticKind::MidiUnconnected
        )
    });
    relocate(&mut scene, name);
    Ok(scene)
}

/// The kind a file in `folder` returns, as a constructor stamps it or Lua
/// types it.
fn expected(folder: &'static str) -> &'static str {
    match folder {
        "wave" | "slope" | "pattern" => "function",
        "effect" => "filter",
        // a layout and a theme are plain tables
        "keyboard" | "layout" | "theme" => "table",
        other => other,
    }
}

/// Moves every diagnostic placed in the wrapping scene to `file`, whose
/// preset it is about.
fn relocate(scene: &mut Scene, file: &str) {
    let reports = scene
        .reports
        .iter_mut()
        .flat_map(|(_, report)| report.diagnostics.iter_mut());
    let filter = scene
        .effect_reports
        .iter_mut()
        .flat_map(|report| report.diagnostics_mut().iter_mut());
    let all = reports
        .chain(filter)
        .chain(&mut scene.tuning_diagnostics)
        .chain(&mut scene.diagnostics);
    for diagnostic in all {
        if diagnostic
            .at
            .as_deref()
            .is_some_and(|at| At::parse(at).file == CHECK)
        {
            diagnostic.at = Some(file.to_string());
        }
    }
}

#[cfg(test)]
mod tests;
