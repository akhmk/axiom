//! Host-only bounded background work. See docs/engineering/RUNTIME.md.
//! No worker is allowed to wait on another job or own the live editor.
mod cache;
mod host;
pub use cache::Cache;
mod pool;
use super::{DocumentId, Error};
pub use host::*;
use std::{
    fmt,
    sync::{
        Arc, Condvar, Mutex, MutexGuard, Weak,
        atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering::Relaxed},
        mpsc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// Runtime-level failure. Storage errors retain their structured outcomes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// Invalid limits, deadline or category.
    Invalid,
    /// Closed scope or inactive parent.
    Owner,
    /// Admission capacity exhausted.
    Full,
    /// Nonblocking admission found the metadata lock occupied.
    Contended,
    /// Managed reservation denied.
    Memory,
    /// A worker could not start or panicked.
    Worker,
    /// Explicit, superseded or inherited cancellation.
    Cancelled,
    /// Deadline elapsed before the commit gate.
    Timeout,
    /// Shutdown already started.
    Stopping,
    /// Previous delivery consumed or worker disconnected.
    Disconnected,
    /// Document or configuration changed.
    Stale,
    /// Application operation failed.
    Operation(Error),
}
impl From<Error> for Failure {
    fn from(e: Error) -> Self {
        Self::Operation(e)
    }
}
impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "runtime {self:?}")
    }
}
impl std::error::Error for Failure {}
/// Admission or execution result.
pub type Result<T> = std::result::Result<T, Failure>;

/// Process-local opaque identity. Zero is never issued.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TaskId(u64);
/// A host registration bound to one lifetime of a workspace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scope {
    domain: u128,
    epoch: u64,
}
/// Host-defined cancellation group within one registration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Group(pub u64);
/// Per-document service slot for replaceable reads only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key(pub u64);
/// Dispatch class in descending order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    /// Time-sensitive foreground assistance.
    Interactive,
    /// User-initiated operations.
    User,
    /// Normal computation or scans.
    Background,
    /// Opportunistic cleanup.
    Maintenance,
}
/// Worker domain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    /// Chunked computation.
    Cpu,
    /// Blocking reads.
    Read,
    /// Ordered effects. Reserved for the storage adapter.
    Storage,
}
/// Trusted host request. Do not accept these values from workspace files.
#[derive(Clone, Copy)]
pub struct Request {
    /// Lifetime registration.
    pub scope: Scope,
    /// Optional narrower owner.
    pub document: Option<DocumentId>,
    /// Optional command lifetime.
    pub group: Option<Group>,
    /// Parent must be running in the same scope.
    pub parent: Option<TaskId>,
    /// Service level.
    pub priority: Priority,
    /// Absolute queue plus execution deadline.
    pub deadline: Option<Instant>,
    /// Conservative estimate of temporary and reply memory.
    pub bytes: usize,
    /// Opt in to latest-only replacement for pure work.
    pub latest: Option<Key>,
    snapshot: usize,
}
impl Request {
    /// Start with no supersession, deadline or charge.
    pub fn new(scope: Scope, priority: Priority) -> Self {
        Self {
            scope,
            priority,
            document: None,
            group: None,
            parent: None,
            deadline: None,
            bytes: 0,
            latest: None,
            snapshot: 0,
        }
    }
}
/// Bounds on calls, including outstanding successful deliveries.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// CPU threads.
    pub cpu: usize,
    /// Blocking read threads. One separate writer is always reserved.
    pub reads: usize,
    /// Total admission slots. Reserve persistence and interactive capacity.
    pub slots: usize,
    /// Slots permitted to each workspace.
    pub per_workspace: usize,
    /// Running tasks per workspace in each non-storage domain.
    pub concurrency: usize,
    /// Maximum charged bytes.
    pub bytes: usize,
    /// Refuse new bulk tasks above this threshold.
    pub soft: usize,
}
impl Default for Limits {
    fn default() -> Self {
        let cpu =
            thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(2).clamp(1, 4));
        Self {
            cpu,
            reads: 2,
            slots: 64,
            per_workspace: 32,
            concurrency: cpu.max(2),
            bytes: 512 << 20,
            soft: 256 << 20,
        }
    }
}
impl Limits {
    /// Conservative small-machine profile.
    pub fn compact() -> Self {
        Self {
            cpu: 1,
            reads: 1,
            slots: 16,
            per_workspace: 8,
            concurrency: 1,
            bytes: 128 << 20,
            soft: 64 << 20,
        }
    }
    /// Apply administrative upper bounds without granting additional capacity.
    pub fn restrict(self, cap: Self) -> Self {
        Self {
            cpu: self.cpu.min(cap.cpu),
            reads: self.reads.min(cap.reads),
            slots: self.slots.min(cap.slots),
            per_workspace: self.per_workspace.min(cap.per_workspace),
            concurrency: self.concurrency.min(cap.concurrency),
            bytes: self.bytes.min(cap.bytes),
            soft: self.soft.min(cap.soft),
        }
    }
}
/// Latest progress sample. No arbitrary text or unbounded event queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    /// Units completed.
    pub done: u32,
    /// Known total if supplied.
    pub total: Option<u32>,
}
/// Observable lifecycle. A request is not proof of termination.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Admitted and waiting.
    Queued,
    /// Worker dispatched.
    Running,
    /// Cooperative stop pending.
    Cancelling,
    /// Too late to cancel.
    Committing,
    /// Single terminal outcome. Inspect the reply for details.
    Finished,
}
const LIVE: u8 = 0;
const CANCEL: u8 = 1;
const EXPIRED: u8 = 2;
const COMMIT: u8 = 3;
const DONE: u8 = 4;

struct Info {
    id: TaskId,
    request: Request,
    lane: Lane,
    created: Instant,
    phase: AtomicU8,
    started: AtomicU8,
    progress: AtomicU64,
}
impl Info {
    fn stop(&self, reason: u8) -> bool {
        self.phase
            .compare_exchange(LIVE, reason, Relaxed, Relaxed)
            .is_ok()
    }
    fn check(&self, now: Instant) -> Result<()> {
        if self.request.deadline.is_some_and(|d| now >= d) {
            self.stop(EXPIRED);
        }
        reason(self.phase.load(Relaxed))
    }
}
fn reason(phase: u8) -> Result<()> {
    match phase {
        CANCEL => Err(Failure::Cancelled),
        EXPIRED => Err(Failure::Timeout),
        _ => Ok(()),
    }
}
/// Borrowed capability for one running task.
pub struct Context<'a>(&'a Info);
impl Context<'_> {
    /// Identity for structured child submission.
    pub fn id(&self) -> TaskId {
        self.0.id
    }
    /// Check at each bounded unit of work.
    pub fn check(&self) -> Result<()> {
        self.0.check(Instant::now())
    }
    /// Replace the progress sample atomically. Zero denotes an unknown total.
    pub fn progress(&self, done: u32, total: Option<u32>) {
        let total = total.filter(|&n| n >= done).unwrap_or(0);
        self.0
            .progress
            .store((u64::from(total) << 32) | u64::from(done), Relaxed)
    }
    fn commit(&self) -> Result<()> {
        self.check()?;
        self.0
            .phase
            .compare_exchange(LIVE, COMMIT, Relaxed, Relaxed)
            .map(|_| ())
            .map_err(|v| reason(v).err().unwrap_or(Failure::Invalid))
    }
}
/// Terminal delivery including separate monotonic timings.
pub struct Report<T> {
    /// Unique admission.
    pub id: TaskId,
    /// Time waiting for a worker.
    pub queued: Duration,
    /// Time in the worker, including cancellation checkpoints.
    pub elapsed: Duration,
    /// Exactly one result.
    pub result: Result<T>,
}
/// One receiver per admission. Keep and drain critical receipts through shutdown.
#[must_use]
pub struct Handle<T> {
    consumed: std::cell::Cell<bool>,
    info: Arc<Info>,
    shared: Weak<Shared>,
    receiver: mpsc::Receiver<(Report<T>, Option<Lease>)>,
}
impl<T> Handle<T> {
    /// Task identity.
    pub fn id(&self) -> TaskId {
        self.info.id
    }
    /// Request cancellation. False after commit or another terminal decision.
    pub fn cancel(&self) -> bool {
        self.shared.upgrade().is_some_and(|s| s.cancel(self.id()))
    }
    /// Latest sampled units.
    pub fn progress(&self) -> Progress {
        let v = self.info.progress.load(Relaxed);
        let total = (v >> 32) as u32;
        Progress {
            done: v as u32,
            total: (total > 0).then_some(total),
        }
    }
    /// Sample state, observing an expired deadline if necessary.
    pub fn state(&self) -> State {
        let _ = self.info.check(Instant::now());
        match self.info.phase.load(Relaxed) {
            CANCEL | EXPIRED => State::Cancelling,
            COMMIT => State::Committing,
            DONE => State::Finished,
            _ if self.info.started.load(Relaxed) != 0 => State::Running,
            _ => State::Queued,
        }
    }
    /// Nonblocking one-shot delivery. Ownership of result memory transfers to the caller.
    pub fn poll(&self) -> Result<Option<Report<T>>> {
        if self.consumed.get() {
            return Err(Failure::Disconnected);
        }
        match self.receiver.try_recv() {
            Ok((r, _)) => {
                self.consumed.set(true);
                Ok(Some(r))
            }
            Err(mpsc::TryRecvError::Empty) => Ok(None),
            Err(_) => Err(Failure::Disconnected),
        }
    }
    /// For orchestration outside input dispatch. A wait timeout does not cancel a job.
    pub fn wait(&self, limit: Duration) -> Result<Option<Report<T>>> {
        if self.consumed.get() {
            return Err(Failure::Disconnected);
        }
        match self.receiver.recv_timeout(limit) {
            Ok((r, _)) => {
                self.consumed.set(true);
                Ok(Some(r))
            }
            Err(mpsc::RecvTimeoutError::Timeout) => Ok(None),
            Err(_) => Err(Failure::Disconnected),
        }
    }
}
impl<T> Drop for Handle<T> {
    fn drop(&mut self) {
        if !self.consumed.get() {
            if let Some(shared) = self.shared.upgrade() {
                shared.abandoned()
            }
        }
        if self.info.lane != Lane::Storage && self.info.phase.load(Relaxed) == LIVE {
            self.cancel();
        }
    }
}
/// Local aggregate counters. Bytes are reservations, never process RSS.
#[derive(Default, Clone, Copy, Debug)]
pub struct Diagnostics {
    /// Pending jobs.
    pub queued: usize,
    /// Running CPU, read and ordered writer counts.
    pub running: [usize; 3],
    /// Admitted work including unread successes.
    pub slots: usize,
    /// Total estimated bytes.
    pub bytes: usize,
    /// Logical snapshot bytes charged to outstanding work.
    pub snapshot_bytes: usize,
    /// Reserved capacity for rebuildable caches, included in bytes.
    pub cache_bytes: usize,
    /// Total successful jobs.
    pub completed: u64,
    /// Cooperative cancellations.
    pub cancelled: u64,
    /// Deadline failures.
    pub timed_out: u64,
    /// Other failures including worker panics.
    pub failed: u64,
    /// Capacity, ownership or policy refusals.
    pub rejected: u64,
    /// Host rejected an obsolete result.
    pub stale: u64,
    /// Maximum pending age at observation.
    pub oldest: Duration,
    /// Accumulated busy time in each domain.
    pub busy: [Duration; 3],
    /// Handles dropped without collecting an outcome.
    pub abandoned: u64,
}
/// Fixed worker domains. Shutdown explicitly and poll outstanding receipts.
pub struct Runtime {
    shared: Arc<Shared>,
    workers: Vec<JoinHandle<()>>,
    // The joining owner must never move into one of its own jobs.
    owner: std::marker::PhantomData<MutexGuard<'static, ()>>,
}
use pool::{Lease, Shared};
