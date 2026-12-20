//! Each command's result as data, and as people read it.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::input::keyboard::Gating;
use crate::spec::{Config, Device, Diagnostic, Scene, Severity};

use super::format::Pretty;
use super::table;

mod check;
mod config;
mod doctor;
mod edit;

pub use self::check::{
    Check, Checks, DiagnosticReport, EnvelopeReport, FilterReport, InstrumentReport, NodeReport,
    SequenceReport,
};
pub use self::config::{
    ConfigReport, InputAudioReport, InputReport, LatencyReport, Limits, LogReport, TuiReport,
    OUTDATED,
};
pub use self::doctor::{Doctor, Environment, GatingName, Midi, MidiPort, MissingStock};
pub use self::edit::{Custom, EditPath, FileAction, FileChange, Luarc, SyncPlan};

/// `dawesome version`: the release, which also versions every other
/// command's fields.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Version {
    pub version: String,
}

impl Pretty for Version {
    fn pretty(&self, _color: bool) -> String {
        format!("dawesome {}\n", self.version)
    }
}

impl Pretty for crate::install::InstallReport {
    fn pretty(&self, _color: bool) -> String {
        let bin = crate::install::BIN;
        let location = &self.location;
        let mut out = format!("{bin} installed to {location}\n");
        if let Some(profile) = &self.added_to {
            let _ = writeln!(
                out,
                "added {location} to $PATH in {profile}; open a new terminal to use it"
            );
        }
        if let Some(fix) = &self.fix {
            let _ = writeln!(out, "{location} not in $PATH. To fix, run:\n  {fix}");
        }
        let _ = writeln!(out, "To launch into play, run:\n  {}", self.launch);
        out
    }
}

impl Pretty for crate::install::UninstallReport {
    fn pretty(&self, _color: bool) -> String {
        let Some(binary) = &self.binary else {
            return "nothing removed\n".to_string();
        };
        let mut out = format!("removed {}\n", binary.display());
        if let Some(unpath) = &self.unpath {
            let _ = writeln!(
                out,
                "removed {} from $PATH in {}",
                unpath.location, unpath.profile
            );
        }
        for folder in &self.folders {
            let _ = writeln!(out, "removed {}", folder.display());
        }
        out
    }
}

impl Pretty for crate::update::Updated {
    fn pretty(&self, color: bool) -> String {
        let mut out = self.outcome.pretty(color);
        if let Some(crate::update::Sync::Synced { files }) = &self.sync {
            for file in files {
                out += &edit::file_line(file.action.verb(), &file.path);
            }
        }
        out
    }
}

impl Pretty for crate::update::Outcome {
    fn pretty(&self, _color: bool) -> String {
        use crate::update::Outcome;
        match self {
            Outcome::Current { version } => format!("dawesome {version} is current\n"),
            Outcome::Installed { from, to, .. } => format!("dawesome {from} -> {to}\n"),
            Outcome::Checked { from, to, .. } if from == to => {
                format!("dawesome {from} is current (dry run: {to} downloaded and verified)\n")
            }
            Outcome::Checked { from, to, .. } => {
                format!("dawesome {from} -> {to} (dry run: downloaded and verified)\n")
            }
        }
    }
}

/// Diagnostics from `least` up to below `warn`; warnings go to stderr,
/// drawn by [`super::diagnostics`], and every one is in the data.
fn quiet(
    diagnostics: &[DiagnosticReport],
    least: Severity,
) -> impl Iterator<Item = &DiagnosticReport> {
    diagnostics
        .iter()
        .filter(move |d| (least..Severity::Warn).contains(&d.severity))
}

#[cfg(test)]
mod tests;
