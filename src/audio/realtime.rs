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
#[cfg(target_os = "linux")]
mod watch;

use std::io;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle, Thread};
use std::time::Duration;

use super::device::{Realtime, Stats};

/// What the audio thread asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Request {
    pub priority: u32,
    /// CPU a realtime thread may use without sleeping before the kernel
    /// stops the process, so a stuck callback cannot freeze the machine
    pub cpu_limit: Duration,
}

/// The most the system grants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Limits {
    pub priority: u32,
    pub cpu_limit: Duration,
}

impl Limits {
    #[cfg(test)]
    fn into_request(self) -> Request {
        Request {
            priority: self.priority,
            cpu_limit: self.cpu_limit,
        }
    }
}

impl Request {
    /// This request, lowered to what `limits` allow.
    pub(crate) fn within(&self, limits: &Limits) -> Request {
        Request {
            priority: self.priority.min(limits.priority),
            cpu_limit: self.cpu_limit.min(limits.cpu_limit),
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
type Demote = dyn Fn(Target) -> Result<(), String> + Send;

struct Shared {
    /// the thread waiting to be promoted, 0 for none; written last
    tid: AtomicI64,
    pthread: AtomicU64,
    stop: AtomicBool,
    /// the thread last promoted, for the watcher to demote
    promoted: Mutex<Option<Target>>,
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
    /// records what became of it in `stats`. One that runs past its soft
    /// CPU limit is demoted to normal priority.
    pub(crate) fn spawn(request: Request, stats: Arc<Stats>) -> io::Result<Self> {
        Self::with(request, stats, os::promote, os::demote)
    }

    fn with(
        request: Request,
        stats: Arc<Stats>,
        promote: impl Fn(Target, &Request) -> Outcome + Send + 'static,
        demote: impl Fn(Target) -> Result<(), String> + Send + 'static,
    ) -> io::Result<Self> {
        let shared = Arc::new(Shared {
            tid: AtomicI64::new(0),
            pthread: AtomicU64::new(0),
            stop: AtomicBool::new(false),
            promoted: Mutex::new(None),
        });
        // before the helper, so no thread is promoted unwatched
        #[cfg(target_os = "linux")]
        let watcher =
            watch::Watcher::spawn(Arc::clone(&shared), Arc::clone(&stats), Box::new(demote))?;
        #[cfg(not(target_os = "linux"))]
        drop(demote);
        let theirs = Arc::clone(&shared);
        let promote: Box<Promote> = Box::new(promote);
        let helper = thread::Builder::new()
            .name("realtime".into())
            .spawn(move || serve(&theirs, &request, &stats, &promote))?;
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

/// The helper could not start, so the callback stays at normal priority.
pub(crate) fn helper_failed(error: &io::Error) {
    events::helper_failed(error);
}

fn serve(shared: &Shared, request: &Request, stats: &Stats, promote: &Promote) {
    loop {
        thread::park();
        if shared.stop.load(Ordering::Acquire) {
            return;
        }
        // park may return without an unpark
        let tid = shared.tid.swap(0, Ordering::Acquire);
        if tid > 0 {
            let target = Target {
                tid,
                pthread: shared.pthread.load(Ordering::Relaxed),
            };
            let outcome = promote(target, request);
            match outcome {
                Outcome::Promoted { .. } => {
                    // before recording, so the watcher can demote it at once
                    *shared
                        .promoted
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner) = Some(target);
                    stats.record_realtime(Realtime::Promoted);
                }
                Outcome::Refused { .. } => stats.record_realtime(Realtime::Refused),
                Outcome::Unsupported => {}
            }
            events::outcome(tid, request, &outcome);
        }
    }
}

#[cfg(test)]
mod tests;
