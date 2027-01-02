//! `SCHED_FIFO` when this user's `rtprio` limit allows it, else rtkit over
//! the D-Bus system bus.

use std::io;
use std::time::Duration;

use rustix::process::{getrlimit, setrlimit, Resource, Rlimit};
use thread_priority::{
    set_thread_priority_and_policy, thread_native_id, NormalThreadSchedulePolicy,
    RealtimeThreadSchedulePolicy, ThreadPriority, ThreadPriorityValue, ThreadSchedulePolicy,
};
use zbus::blocking::Connection;
use zbus::zvariant::OwnedValue;

use super::{Limits, Outcome, Readiness, Request, Target, Via};

const RTKIT: &str = "org.freedesktop.RealtimeKit1";
const RTKIT_PATH: &str = "/org/freedesktop/RealtimeKit1";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

#[derive(Debug, thiserror::Error)]
enum Error {
    #[error("system bus: {0}")]
    Bus(#[from] zbus::Error),
    #[error("rtkit property {0} has an unexpected type")]
    Property(&'static str),
    #[error("setting the realtime CPU limit: {0}")]
    CpuLimit(io::Error),
    #[error("this user's rtprio limit is {limit}, under {priority}")]
    Rtprio { limit: u64, priority: u32 },
    #[error("priority {0} is out of range")]
    Priority(u32),
    #[error("{0}")]
    Scheduler(thread_priority::Error),
}

// pthread_t is 32 bits on 32-bit ARM
#[allow(clippy::useless_conversion)]
pub(super) fn current() -> Option<Target> {
    Some(Target {
        tid: i64::from(rustix::thread::gettid().as_raw_nonzero().get()),
        pthread: u64::from(thread_native_id()),
    })
}

pub(super) fn promote(target: Target, request: &Request) -> Outcome {
    let direct = match fifo(target, request) {
        Ok(()) => {
            return Outcome::Promoted {
                via: Via::Direct,
                priority: request.priority,
            }
        }
        Err(error) => error.to_string(),
    };
    match rtkit(target, request) {
        Ok(priority) => Outcome::Promoted {
            via: Via::Rtkit,
            priority,
        },
        Err(error) => Outcome::Refused {
            direct,
            rtkit: error.to_string(),
        },
    }
}

fn fifo(target: Target, request: &Request) -> Result<(), Error> {
    let priority = u8::try_from(request.priority)
        .ok()
        .and_then(|priority| ThreadPriorityValue::try_from(priority).ok())
        .ok_or(Error::Priority(request.priority))?;
    if let Some(limit) = rtprio_short_of(request.priority) {
        return Err(Error::Rtprio {
            limit,
            priority: request.priority,
        });
    }
    cpu_limit(request.cpu_limit).map_err(Error::CpuLimit)?;
    set_thread_priority_and_policy(
        target.pthread as thread_priority::ThreadId,
        ThreadPriority::Crossplatform(priority),
        ThreadSchedulePolicy::Realtime(RealtimeThreadSchedulePolicy::Fifo),
    )
    .map_err(Error::Scheduler)
}

/// rtkit grants a thread only once the process caps its realtime CPU at
/// or under rtkit's own maximum.
fn rtkit(target: Target, request: &Request) -> Result<u32, Error> {
    let bus = Connection::system()?;
    let asked = request.within(&rtkit_limits(&bus)?);
    cpu_limit(asked.cpu_limit).map_err(Error::CpuLimit)?;
    // a refusal here leaves the new limit set: rtkit checks it first
    let pid = u64::from(std::process::id());
    bus.call_method(
        Some(RTKIT),
        RTKIT_PATH,
        Some(RTKIT),
        "MakeThreadRealtimeWithPID",
        &(pid, target.tid as u64, asked.priority),
    )?;
    Ok(asked.priority)
}

/// Back to normal priority, so the thread stops counting against its
/// realtime CPU limit.
pub(super) fn demote(target: Target) -> Result<(), String> {
    // this also renices the calling thread to Min's nice 19, which any
    // thread may set for itself; the watcher only waits on a signal
    set_thread_priority_and_policy(
        target.pthread as thread_priority::ThreadId,
        ThreadPriority::Min,
        ThreadSchedulePolicy::Normal(NormalThreadSchedulePolicy::Other),
    )
    .map_err(|error| error.to_string())
}

fn rtkit_limits(bus: &Connection) -> Result<Limits, Error> {
    Ok(Limits {
        priority: property::<i32>(bus, "MaxRealtimePriority")?.max(0) as u32,
        cpu_limit: Duration::from_micros(property::<i64>(bus, "RTTimeUSecMax")?.max(0) as u64),
    })
}

/// The `rtprio` limit first, as promotion tries it, then rtkit.
pub(super) fn readiness(priority: u32) -> Readiness {
    let Some(limit) = rtprio_short_of(priority) else {
        return Readiness::Direct;
    };
    let direct = Error::Rtprio { limit, priority }.to_string();
    match Connection::system()
        .map_err(Error::from)
        .and_then(|bus| rtkit_limits(&bus))
    {
        Ok(limits) => Readiness::Rtkit {
            priority: priority.min(limits.priority),
        },
        Err(error) => Readiness::Unavailable {
            direct,
            rtkit: error.to_string(),
        },
    }
}

/// This user's `rtprio` limit, when it is under `priority`.
fn rtprio_short_of(priority: u32) -> Option<u64> {
    // None is unlimited
    getrlimit(Resource::Rtprio)
        .current
        .filter(|&limit| limit < u64::from(priority))
}

fn property<T: TryFrom<OwnedValue>>(bus: &Connection, name: &'static str) -> Result<T, Error> {
    let reply = bus.call_method(
        Some(RTKIT),
        RTKIT_PATH,
        Some(PROPERTIES),
        "Get",
        &(RTKIT, name),
    )?;
    let value: OwnedValue = reply.body().deserialize()?;
    T::try_from(value).map_err(|_| Error::Property(name))
}

/// Past the soft limit of CPU without sleeping, a realtime thread's
/// process gets SIGXCPU, which the watcher answers by demoting it; past the
/// hard limit, SIGKILL. rtkit checks the hard limit against its maximum.
fn cpu_limit(asked: Duration) -> io::Result<()> {
    let existing = getrlimit(Resource::Rttime)
        .maximum
        .map(Duration::from_micros);
    let (soft, hard) = cpu_limits(asked, existing);
    setrlimit(
        Resource::Rttime,
        Rlimit {
            current: Some(micros(soft)),
            maximum: Some(micros(hard)),
        },
    )
    .map_err(io::Error::from)
}

/// The soft and hard limits for `asked`, never above the `hard` limit
/// already set (None is unlimited): only root may raise it. At soft ==
/// hard, SIGKILL follows SIGXCPU with no time to demote.
pub(super) fn cpu_limits(asked: Duration, hard: Option<Duration>) -> (Duration, Duration) {
    let hard = hard.map_or(asked, |hard| hard.min(asked));
    (hard / 2, hard)
}

fn micros(limit: Duration) -> u64 {
    u64::try_from(limit.as_micros()).unwrap_or(u64::MAX)
}
