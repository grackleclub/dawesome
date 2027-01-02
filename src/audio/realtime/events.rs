//! What became of each request for realtime priority, under the target of
//! the stream that asked.

use std::io;

use super::{Outcome, Request, Via};
use crate::spec::StreamName;

// a tracing target must be a literal, so each stream's is spelled out
macro_rules! on {
    ($stream:expr, $level:ident, $($event:tt)+) => {
        match $stream {
            StreamName::InputAudio => tracing::$level!(target: "input.audio", $($event)+),
            _ => tracing::$level!(target: "output.audio", $($event)+),
        }
    };
}

pub(super) fn helper_failed(stream: StreamName, error: &io::Error) {
    on!(
        stream,
        warn,
        error = %error,
        alert = true,
        "not realtime: helper thread did not start"
    );
}

pub(super) fn outcome(stream: StreamName, tid: i64, request: &Request, outcome: &Outcome) {
    match outcome {
        Outcome::Promoted { via, priority } => on!(
            stream,
            info,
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
        Outcome::Refused { direct, rtkit } => on!(
            stream,
            warn,
            tid,
            direct = direct.as_str(),
            rtkit = rtkit.as_str(),
            alert = true,
            "not realtime"
        ),
        Outcome::Unsupported => {}
    }
}

pub(super) fn demoted(stream: StreamName, tid: i64, demotions: u64) {
    on!(
        stream,
        error,
        tid,
        demotions,
        alert = true,
        "realtime cpu limit passed: demoted to normal priority"
    );
}

pub(super) fn not_demoted(stream: StreamName, tid: i64, error: &str) {
    on!(
        stream,
        error,
        tid,
        error,
        alert = true,
        "realtime cpu limit passed: not demoted"
    );
}

pub(super) fn capped(stream: StreamName, demotions: u64, demotions_max: u32) {
    on!(
        stream,
        warn,
        demotions,
        demotions_max,
        alert = true,
        "realtime demotions reached their cap: normal priority for the rest of the run"
    );
}
