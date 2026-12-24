//! What a scene's `effects` list holds, as plain data.

use super::{Diagnostic, Filter, FilterReport};

/// One effect on the summed output.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    Filter(Filter),
    Script(Script),
}

/// A Lua file that returns `daw.dsp`. Its text is kept, not a function,
/// because the audio thread runs it in a Lua state of its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Script {
    /// what Lua calls the file in its errors
    pub name: String,
    pub source: String,
}

/// What `check` shows about one effect.
#[derive(Clone, Debug)]
pub enum EffectReport {
    Filter(FilterReport),
    Script(ScriptReport),
}

#[derive(Clone, Debug)]
pub struct ScriptReport {
    /// the file, as the scene's folder or the home folder names it
    pub name: String,
    pub diagnostics: Vec<Diagnostic>,
}

impl EffectReport {
    /// What diagnostics about it are filed under.
    pub fn label(&self) -> &str {
        match self {
            Self::Filter(_) => "filter",
            Self::Script(script) => &script.name,
        }
    }

    pub fn diagnostics(&self) -> &[Diagnostic] {
        match self {
            Self::Filter(filter) => &filter.diagnostics,
            Self::Script(script) => &script.diagnostics,
        }
    }

    pub fn diagnostics_mut(&mut self) -> &mut Vec<Diagnostic> {
        match self {
            Self::Filter(filter) => &mut filter.diagnostics,
            Self::Script(script) => &mut script.diagnostics,
        }
    }
}
