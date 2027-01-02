//! Realtime priority for the audio callback's thread, so other processes
//! cannot delay it past its deadline. The callback only names its thread;
//! a helper thread makes the slow request, which can take longer than a
//! buffer.

// only Linux asks; elsewhere every outcome is Unsupported
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

mod events;
#[cfg(target_os = "linux")]
#[path = "realtime/linux.rs"]
mod os;
#[cfg(not(target_os = "linux"))]
#[path = "realtime/other.rs"]
mod os;
mod recover;
#[cfg(target_os = "linux")]
mod watch;

use std::io;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread::{self, JoinHandle, Thread};
use std::time::Duration;

use super::device::{Promotion, Realtime, Stats};
use crate::spec::StreamName;
use recover::Recovery;

/// A callback at or over this fraction of its deadline is not clean, so a
/// demoted one waits longer to be promoted again.
pub(crate) const HEAVY_LOAD: f32 = 0.5;

/// How often the helper looks at the load while a clean stretch runs.
const TICK: Duration = Duration::from_millis(10);

/// What the audio thread asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Request {
    pub priority: u32,
    /// CPU a realtime thread may use without sleeping before the kernel
    /// stops the process, so a stuck callback cannot freeze the machine
    pub cpu_limit: Duration,
    /// clean time at normal priority before a demoted thread is promoted
    /// again; doubles after each demotion
    pub recover: Duration,
    /// demotions in one run before no thread is promoted again
    pub demotions_max: u32,
}

/// The most the system grants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Limits {
    pub priority: u32,
    pub cpu_limit: Duration,
}

impl Request {
    /// This request, lowered to what `limits` allow.
    pub(crate) fn within(&self, limits: &Limits) -> Request {
        Request {
            priority: self.priority.min(limits.priority),
            cpu_limit: self.cpu_limit.min(limits.cpu_limit),
            ..*self
        }
    }
}

/// One thread, as the two ways of promoting it name it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Target {
    /// the kernel's thread id, which rtkit takes
    pub tid: i64,
    /// the pthread handle, which `SCHED_FIFO` is set through
    pub pthread: u64,
}

/// How the thread was promoted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Via {
    /// `SCHED_FIFO`, allowed by this user's `rtprio` limit
    Direct,
    /// rtkit, the system service that grants it to users without one
    Rtkit,
}

/// What became of one request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Promoted {
        via: Via,
        priority: u32,
    },
    /// both ways failed; each reason as the OS or rtkit gave it
    Refused {
        direct: String,
        rtkit: String,
    },
    /// this platform has no way to ask
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    Unsupported,
}

/// Whether a request for `priority` would be granted, found without
/// opening a stream.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Readiness {
    /// priority 0 turns promotion off
    Off,
    /// this user's `rtprio` limit allows `SCHED_FIFO` directly
    Direct,
    /// rtkit answers, and grants up to `priority`
    Rtkit { priority: u32 },
    /// neither way would work; each reason as found
    Unavailable { direct: String, rtkit: String },
    /// the OS promotes the callback itself, or cpal does
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    NotNeeded,
}

/// Whether a request for `priority` would be granted on this machine.
pub(crate) fn readiness(priority: u32) -> Readiness {
    if priority == 0 {
        return Readiness::Off;
    }
    os::readiness(priority)
}

type Promote = dyn Fn(Target, &Request) -> Outcome + Send;
type Demote = dyn Fn(Target) -> Result<(), String> + Send + Sync;

struct Shared {
    /// the thread waiting to be promoted, 0 for none; written last
    tid: AtomicI64,
    pthread: AtomicU64,
    stop: AtomicBool,
    /// the thread last promoted, for the watcher to demote
    promoted: Mutex<Option<Target>>,
    stats: Arc<Stats>,
    stream: StreamName,
    demote: Box<Demote>,
    /// woken after a demotion; set once the helper runs
    helper: OnceLock<Thread>,
}

impl Shared {
    fn promotion(&self) -> &Promotion {
        self.stats.promotion(self.stream)
    }
}

/// Owns the helper thread; dropping it stops the helper.
pub(crate) struct Promoter {
    shared: Arc<Shared>,
    helper: Option<JoinHandle<()>>,
    #[cfg(target_os = "linux")]
    _watcher: watch::Watcher,
}

/// The audio thread's end: names its thread and wakes the helper.
#[derive(Clone)]
pub(crate) struct Ask {
    shared: Arc<Shared>,
    helper: Thread,
}

impl Promoter {
    /// A helper that promotes each thread that asks, per `request`, and
    /// records what became of it in `stats` under `stream`. One that runs
    /// past its soft CPU limit is demoted to normal priority.
    pub(crate) fn spawn(
        request: Request,
        stats: Arc<Stats>,
        stream: StreamName,
    ) -> io::Result<Self> {
        Self::with(request, stats, stream, os::promote, os::demote)
    }

    fn with(
        request: Request,
        stats: Arc<Stats>,
        stream: StreamName,
        promote: impl Fn(Target, &Request) -> Outcome + Send + 'static,
        demote: impl Fn(Target) -> Result<(), String> + Send + Sync + 'static,
    ) -> io::Result<Self> {
        let shared = Arc::new(Shared {
            tid: AtomicI64::new(0),
            pthread: AtomicU64::new(0),
            stop: AtomicBool::new(false),
            promoted: Mutex::new(None),
            stats,
            stream,
            demote: Box::new(demote),
            helper: OnceLock::new(),
        });
        // before the helper, so no thread is promoted unwatched
        #[cfg(target_os = "linux")]
        let watcher = watch::Watcher::spawn(Arc::clone(&shared))?;
        let theirs = Arc::clone(&shared);
        let promote: Box<Promote> = Box::new(promote);
        let helper = thread::Builder::new()
            .name("realtime".into())
            .spawn(move || serve(&theirs, &request, &promote))?;
        let _ = shared.helper.set(helper.thread().clone());
        Ok(Self {
            shared,
            helper: Some(helper),
            #[cfg(target_os = "linux")]
            _watcher: watcher,
        })
    }

    pub(crate) fn ask(&self) -> Ask {
        let helper = self
            .helper
            .as_ref()
            .map(|handle| handle.thread().clone())
            .expect("the helper runs until drop");
        Ask {
            shared: Arc::clone(&self.shared),
            helper,
        }
    }

    /// Demote as a SIGXCPU would.
    #[cfg(test)]
    fn runaway(&self) {
        runaway(&self.shared);
    }
}

impl Drop for Promoter {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        if let Some(helper) = self.helper.take() {
            helper.thread().unpark();
            let _ = helper.join();
        }
    }
}

impl Ask {
    /// Ask for the calling thread. Never blocks or allocates, so the
    /// audio callback may call it.
    pub(crate) fn current_thread(&self) {
        if let Some(target) = os::current() {
            self.shared.pthread.store(target.pthread, Ordering::Relaxed);
            self.shared.tid.store(target.tid, Ordering::Release);
            self.helper.unpark();
        }
    }
}

/// The helper could not start, so `stream`'s callback stays at normal
/// priority.
pub(crate) fn helper_failed(stream: StreamName, error: &io::Error) {
    events::helper_failed(stream, error);
}

fn serve(shared: &Shared, request: &Request, promote: &Promote) {
    let stats = shared.promotion();
    let mut recovery = Recovery::new(shared.stream);
    let mut latest = None;
    loop {
        if recovery.pending() {
            thread::park_timeout(TICK);
        } else {
            thread::park();
        }
        if shared.stop.load(Ordering::Acquire) {
            return;
        }
        recovery.observe(stats, request);
        // park may return without an unpark
        let tid = shared.tid.swap(0, Ordering::Acquire);
        if tid > 0 {
            let target = Target {
                tid,
                pthread: shared.pthread.load(Ordering::Relaxed),
            };
            latest = Some(target);
            if recovery.asked(stats) {
                promote_one(shared, request, promote, target);
            }
        }
        if recovery.due(stats, request) {
            if let Some(target) = latest {
                promote_one(shared, request, promote, target);
            }
        }
    }
}

fn promote_one(shared: &Shared, request: &Request, promote: &Promote, target: Target) {
    let outcome = promote(target, request);
    match outcome {
        Outcome::Promoted { .. } => {
            // before recording, so the watcher can demote it at once
            *shared
                .promoted
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(target);
            shared.promotion().record(Realtime::Promoted);
        }
        Outcome::Refused { .. } => shared.promotion().record(Realtime::Refused),
        Outcome::Unsupported => {}
    }
    events::outcome(shared.stream, target.tid, request, &outcome);
}

/// Drops the promoted thread, past its soft CPU limit, to normal priority
/// and wakes the helper to time its recovery.
fn runaway(shared: &Shared) {
    let promoted = shared
        .promoted
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();
    let Some(target) = promoted else {
        return;
    };
    match (shared.demote)(target) {
        Ok(()) => {
            let demotions = shared.promotion().record_demotion();
            shared.promotion().record(Realtime::Demoted);
            events::demoted(shared.stream, target.tid, demotions);
            if let Some(helper) = shared.helper.get() {
                helper.unpark();
            }
        }
        Err(error) => events::not_demoted(shared.stream, target.tid, &error),
    }
}

#[cfg(test)]
mod tests;
