//! One event per [`crate::diagnostic::Cli`] notice; a failed command is
//! an error.

use tracing::{error, info, warn};

use super::{Where, TARGET};

pub(super) fn command(w: &Where, error: &str) {
    error!(
        target: TARGET,
        kind = "command",
        error = error,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn outdated(w: &Where, missing: usize, since: Option<&str>) {
    warn!(
        target: TARGET,
        kind = "outdated",
        missing,
        since,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn file_kept(w: &Where, path: &str) {
    warn!(
        target: TARGET,
        kind = "file_kept",
        path = path,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn stock_edited(w: &Where, path: &str) {
    warn!(
        target: TARGET,
        kind = "stock_edited",
        path,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn stock_dropped(w: &Where, path: &str) {
    warn!(
        target: TARGET,
        kind = "stock_dropped",
        path,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn stock_unrecorded(w: &Where, path: &str) {
    warn!(
        target: TARGET,
        kind = "stock_unrecorded",
        path,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn folders_kept(w: &Where) {
    warn!(
        target: TARGET,
        kind = "folders_kept",
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn no_token(w: &Where, looked: &str, per_hour: u32) {
    warn!(
        target: TARGET,
        kind = "no_token",
        looked = looked,
        per_hour,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn token_rejected(w: &Where) {
    warn!(
        target: TARGET,
        kind = "token_rejected",
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn sync_failed(w: &Where, status: &str) {
    warn!(
        target: TARGET,
        kind = "sync_failed",
        status = status,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn sync_not_run(w: &Where, error: &str) {
    warn!(
        target: TARGET,
        kind = "sync_not_run",
        error = error,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn path_not_restored(w: &Where, why: &str) {
    warn!(
        target: TARGET,
        kind = "path_not_restored",
        why = why,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn not_removed(w: &Where, folder: &str, error: &str) {
    warn!(
        target: TARGET,
        kind = "not_removed",
        folder = folder,
        error = error,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn doctor_warning(w: &Where, warning: &str) {
    warn!(
        target: TARGET,
        kind = "doctor_warning",
        warning = warning,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn luarc_unreadable(w: &Where, path: &str, error: &str) {
    warn!(
        target: TARGET,
        kind = "luarc_unreadable",
        path = path,
        error = error,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn unlogged(w: &Where, error: &str) {
    warn!(
        target: TARGET,
        kind = "unlogged",
        error = error,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn setting_dropped(w: &Where, key: &str) {
    error!(
        target: TARGET,
        kind = "setting_dropped",
        key,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn settings_not_rewritten(w: &Where, reason: &str, cause: &str) {
    warn!(
        target: TARGET,
        kind = "settings_not_rewritten",
        reason,
        cause,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn overruns(w: &Where, count: u64, buffer: u32) {
    warn!(
        target: TARGET,
        kind = "overruns",
        count,
        buffer,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn stalls(w: &Where, count: u64) {
    warn!(
        target: TARGET,
        kind = "stalls",
        count,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn device_errors(w: &Where, count: u64) {
    warn!(
        target: TARGET,
        kind = "device_errors",
        count,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn midi_not_found(w: &Where, device: &str) {
    warn!(
        target: TARGET,
        kind = "midi_not_found",
        device,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn midi_failed(w: &Where, error: &str) {
    warn!(
        target: TARGET,
        kind = "midi_failed",
        error,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn device_not_written(w: &Where, error: &str) {
    warn!(
        target: TARGET,
        kind = "device_not_written",
        error,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn index_not_refreshed(w: &Where, error: &str) {
    warn!(
        target: TARGET,
        kind = "index_not_refreshed",
        error,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}

pub(super) fn settings_rewritten(w: &Where, added: usize) {
    info!(
        target: TARGET,
        kind = "settings_rewritten",
        added,
        file = w.file,
        line = w.line,
        col = w.col,
        help = w.help.as_deref(),
        "{}",
        w.message
    );
}
