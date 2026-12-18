use crate::spec::Severity;

/// What a command tells the person running it that they can act on.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Cli {
    /// a command that failed, with no source line to show
    #[error("{error}")]
    Command { error: String },
    /// settings.lua lacks `missing` options added since the version it
    /// names, `since`
    #[error("settings.lua lacks {missing} options{}", since_text(since))]
    Outdated {
        missing: usize,
        since: Option<String>,
    },
    #[error("not a terminal, so changed stock files are kept")]
    FileKept { path: String },
    #[error("not a terminal, so nothing is removed")]
    FoldersKept,
    #[error(
        "no GitHub token in {looked}; unauthenticated requests are limited to {per_hour} an hour"
    )]
    NoToken { looked: String, per_hour: u32 },
    #[error("GitHub rejected the token; retrying unauthenticated")]
    TokenRejected,
    #[error("synth edit --sync failed: {status}")]
    SyncFailed { status: String },
    #[error("could not run synth edit --sync: {error}")]
    SyncNotRun { error: String },
    #[error("PATH line not restored: {why}")]
    PathNotRestored { why: String },
    #[error("{folder} not removed: {error}")]
    NotRemoved { folder: String, error: String },
    /// something about the environment that will sound or play wrong
    #[error("{warning}")]
    DoctorWarning { warning: String },
    #[error("cannot read {path}: {error}")]
    LuarcUnreadable { path: String, error: String },
    /// a key settings.lua sets that this version has no option for, so
    /// sync leaves the file as it is
    #[error("{key} is no option in this synth, so settings.lua is left as it is")]
    SettingDropped { key: String },
    /// the log file did not open, so this run records nothing
    #[error("nothing is logged: {error}")]
    Unlogged { error: String },
}

impl Cli {
    pub fn severity(&self) -> Severity {
        match self {
            Self::Command { .. } | Self::SettingDropped { .. } => Severity::Error,
            _ => Severity::Warn,
        }
    }
}

fn since_text(since: &Option<String>) -> String {
    since
        .as_deref()
        .map(|since| format!(" added since {since}"))
        .unwrap_or_default()
}
