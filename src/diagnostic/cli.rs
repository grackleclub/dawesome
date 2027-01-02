use crate::spec::{Severity, StreamName};

/// What a command tells the person running it that they can act on.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Cli {
    /// a command that failed, with no source line to show
    #[error("{error}")]
    Command { error: String },
    /// settings.lua lacks `missing` options added since the version it
    /// names, `since`
    #[error("settings.lua is missing {missing} options")]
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
    #[error("dawesome edit --sync failed: {status}")]
    SyncFailed { status: String },
    #[error("could not run dawesome edit --sync: {error}")]
    SyncNotRun { error: String },
    #[error("PATH line not restored: {why}")]
    PathNotRestored { why: String },
    #[error(
        "{} not removed: {error}",
        super::path_shown(std::path::Path::new(folder))
    )]
    NotRemoved { folder: String, error: String },
    /// something about the environment that will sound or play wrong
    #[error("{warning}")]
    DoctorWarning { warning: String },
    #[error(
        "cannot read {}: {error}",
        super::path_shown(std::path::Path::new(path))
    )]
    LuarcUnreadable { path: String, error: String },
    /// a key settings.lua sets that this version has no option for, so
    /// sync leaves the file as it is
    #[error("{key} is no option in this release, so settings.lua is left as it is")]
    SettingDropped { key: String },
    /// settings.lua cannot be written again safely, so sync leaves it:
    /// `reason` as drawn, short; `cause` in full, for the log
    #[error("settings.lua is left as it is: {reason}")]
    SettingsNotRewritten { reason: String, cause: String },
    /// sync wrote settings.lua again, naming `added` more options
    #[error("rewrote settings.lua ({added} options added; yours kept in settings.lua.bak)")]
    SettingsRewritten { added: usize },
    /// callbacks that ran past their deadline during play, which were heard
    #[error("{count} callbacks ran late at {buffer} frames, each a click or gap")]
    Overruns { count: u64, buffer: u32 },
    /// times the device went silent with no error, each reopened
    #[error("the device went silent {count} times and was reopened")]
    Stalls { count: u64 },
    /// errors the audio driver reported
    #[error("the audio driver reported {count} errors")]
    DeviceErrors { count: u64 },
    /// a stream's callback ran at normal priority, so other programs could
    /// delay it into a gap
    #[error("the {} callback ran at normal priority: realtime was refused", .stream.name())]
    NotRealtime { stream: StreamName },
    /// a stream's callback ran past its realtime CPU limit, so it was
    /// demoted rather than have the kernel end the process
    #[error(
        "the {} callback ran past its realtime CPU limit {count} times and was dropped to \
         normal priority",
        .stream.name()
    )]
    RealtimeDemoted { stream: StreamName, count: u64 },
    /// a MIDI device the scene names, with no port to match
    #[error("MIDI device {device} not found, so it plays nothing")]
    MidiNotFound { device: String },
    #[error("MIDI did not open: {error}")]
    MidiFailed { error: String },
    #[error("no device file written: {error}")]
    DeviceNotWritten { error: String },
    #[error("the home folder's index was not refreshed: {error}")]
    IndexNotRefreshed { error: String },
    /// the log file did not open, so this run records nothing
    #[error("nothing is logged: {error}")]
    Unlogged { error: String },
}

impl Cli {
    pub fn severity(&self) -> Severity {
        match self {
            Self::Command { .. } | Self::SettingDropped { .. } => Severity::Error,
            Self::SettingsRewritten { .. } => Severity::Info,
            _ => Severity::Warn,
        }
    }
}
