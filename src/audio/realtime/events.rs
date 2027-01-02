//! What became of each request for realtime priority.

use std::io;

use tracing::{info, warn};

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
