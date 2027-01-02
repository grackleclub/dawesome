//! What became of each request for realtime priority.

use std::io;

use tracing::{error, info, warn};

use super::{Outcome, Request, Via};

pub(super) fn helper_failed(error: &io::Error) {
    warn!(
        target: "output.audio",
        error = %error,
        alert = true,
        "not realtime: helper thread did not start"
    );
}

pub(super) fn outcome(tid: i64, request: &Request, outcome: &Outcome) {
    match outcome {
        Outcome::Promoted { via, priority } => info!(
            target: "output.audio",
            tid,
            via = match via {
                Via::Direct => "sched_fifo",
                Via::Rtkit => "rtkit",
            },
            priority,
            asked_priority = request.priority,
            cpu_limit_ms = super::super::fault::ms(request.cpu_limit),
            "realtime"
        ),
        Outcome::Refused { direct, rtkit } => warn!(
            target: "output.audio",
            tid,
            direct = direct.as_str(),
            rtkit = rtkit.as_str(),
            alert = true,
            "not realtime"
        ),
        Outcome::Unsupported => {}
    }
}

pub(super) fn demoted(tid: i64) {
    error!(
        target: "output.audio",
        tid,
        alert = true,
        "realtime cpu limit passed: demoted to normal priority"
    );
}

pub(super) fn not_demoted(tid: i64, error: &str) {
    error!(
        target: "output.audio",
        tid,
        error,
        alert = true,
        "realtime cpu limit passed: not demoted"
    );
}
