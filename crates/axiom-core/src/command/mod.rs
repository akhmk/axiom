//! Headless synchronous dispatch. Only the trusted host owns a Session and writer.
//! Inputs cannot supply authority. See the engineering contract for retention.
mod execute;
mod pending;
pub use pending::{Pending, Progress};
pub mod keys;
mod registry;
mod replay;
mod wire;
use crate::{ChangeSet, Snapshot, TextBuffer, Version, cursor::SelectionSet};
use registry::Op;
pub use registry::{Arg, Definition, Effect, Registry, Schema, valid_id};
pub use replay::{Macro, Sequence, State, Step};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};
pub use wire::Envelope;

/// Rejected requests and failed preconditions. No argument or source text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// Malformed identifier.
    Identifier,
    /// Unknown command.
    Unknown,
    /// Duplicate name.
    Duplicate,
    /// Invalid argument or count.
    Arguments,
    /// Unsupported schema or operation.
    Unsupported,
    /// Disabled by host configuration.
    Disabled,
    /// Required state absent or read-only.
    Unavailable,
    /// Insufficient authority.
    Denied,
    /// Different document or view generation.
    Stale,
    /// Invalid mode transition.
    Transition,
    /// Conflicting binding.
    Conflict,
    /// Recursive macro or nested replay.
    Recursion,
    /// Resource limit exceeded.
    Limit,
    /// Cancellation confirmed before execution.
    Cancelled,
    /// Deadline elapsed.
    Timeout,
    /// Buffer or interaction validation failed.
    Core(crate::Error),
}

impl From<crate::Error> for Failure {
    fn from(e: crate::Error) -> Self {
        match e {
            crate::Error::Limit | crate::Error::Overflow => Self::Limit,
            crate::Error::Stale(..) | crate::Error::StaleSelection => Self::Stale,
            _ => Self::Core(e),
        }
    }
}
impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "command: {self:?}")
    }
}
impl std::error::Error for Failure {}
/// Interaction state local to this view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum Mode {
    /// Standard editor.
    Conventional,
    /// Text insertion.
    Insert,
    /// Command-oriented navigation.
    Normal,
    /// Selection mode.
    Visual,
    /// Temporary prompt.
    Command,
}

/// Assigned by the host adapter. External routes are discovery only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Normalized key input.
    Keyboard,
    /// Pointer action.
    Pointer,
    /// Accessibility action.
    Assistive,
    /// Explicit user selection.
    Palette,
    /// Trusted application routine.
    Internal,
    /// External agent.
    Agent,
    /// Extension host.
    Extension,
}

/// Host-supplied effective intersection of principal grants and local policy.
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
pub struct Access {
    /// Document reads.
    pub read: bool,
    /// View mutations.
    pub interact: bool,
    /// Single-buffer edits.
    pub write: bool,
    /// Document write protection independent of grants.
    pub read_only: bool,
    /// Global dispatch switch.
    pub disabled: bool,
}
/// One typed invocation. No ambient authority, raw pointers or serialized code.
#[derive(Clone, Copy)]
pub struct Call<'a> {
    /// Stable command key.
    pub id: &'a str,
    /// Argument schema major.
    pub major: u16,
    /// Exact argument tag.
    pub arg: Arg<'a>,
    /// Positive bounded count.
    pub count: usize,
}
impl<'a> Call<'a> {
    /// Default invocation of a schema-one command.
    pub fn new(id: &'a str) -> Self {
        Self {
            id,
            major: 1,
            arg: Arg::None,
            count: 1,
        }
    }
}
/// A host-created ticket for a single document, view, policy and mode generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    version: Version,
    view: u64,
    epoch: u64,
}
impl Stamp {
    /// Expected document identity and revision.
    pub fn version(self) -> Version {
        self.version
    }
}
/// Delayed work must return the original ticket and pass dispatch again.
#[derive(Clone, Copy)]
pub struct Request<'a> {
    /// Host-resolved ticket.
    pub base: Stamp,
    /// Intent, including schema.
    pub call: Call<'a>,
}
/// Cooperative cancellation and optional deadline for one invocation or sequence.
#[derive(Default, Clone)]
pub struct Budget {
    cancelled: Arc<AtomicBool>,
    deadline: Option<Instant>,
}
impl Budget {
    /// Set a deadline on a new handle.
    pub fn until(deadline: Instant) -> Self {
        Self {
            deadline: Some(deadline),
            ..Self::default()
        }
    }
    /// Request cancellation. A completed edit is never rolled back by this flag.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release)
    }
    pub(crate) fn check(&self) -> Result<(), Failure> {
        if self.cancelled.load(Ordering::Acquire) {
            return Err(Failure::Cancelled);
        }
        if self.deadline.is_some_and(|t| Instant::now() >= t) {
            return Err(Failure::Timeout);
        }
        Ok(())
    }
}
/// A checked intent. Holds no writer or document root.
pub struct Plan<'a> {
    request: Request<'a>,
    def: &'static Definition,
    source: Source,
}
impl Plan<'_> {
    pub(crate) fn travel(&self) -> Option<bool> {
        if let Op::Travel(redo) = self.def.op {
            Some(redo)
        } else {
            None
        }
    }
    /// Preview the effect and requirements before dispatch.
    pub fn definition(&self) -> &'static Definition {
        self.def
    }
    /// Required state at publication.
    pub fn base(&self) -> Stamp {
        self.request.base
    }
}
/// Handoff for one history group. Only emitted when text actually changed.
pub struct History {
    /// Shared original snapshot for inverse data.
    pub original: Snapshot,
    /// Exact old view.
    pub before: SelectionSet,
    /// Paired revisions and changed spans.
    pub delta: ChangeSet,
    /// Resulting view.
    pub after: SelectionSet,
}
/// Inline terminal event. A single event avoids reentrant observers or a queue.
pub struct Receipt {
    /// Validated machine identity.
    pub id: &'static str,
    /// Original host route.
    pub source: Source,
    /// Whether playback generated the action.
    pub playback: bool,
    /// False for a successful no-op.
    pub changed: bool,
    /// New state stamp, also the history group key.
    pub state: Stamp,
    /// Undo inputs for the host. Drop promptly unless retaining under a budget.
    pub history: Option<History>,
}
/// One host-owned view. It cannot publish through a stale root.
pub struct Session<'r> {
    registry: &'r Registry,
    view: SelectionSet,
    stamp: Stamp,
    access: Access,
    modes: Vec<Mode>,
    denied: std::collections::BTreeSet<&'static str>,
    replay: replay::State,
}
impl<'r> Session<'r> {
    /// Read presentation metadata from this session's registry. Check availability
    /// separately and dispatch against a fresh stamp at activation.
    pub fn definition(&self, id: &str) -> Result<&'static Definition, Failure> {
        self.registry.lookup(id)
    }
    pub(crate) fn stage(&self) -> Self {
        Self {
            registry: self.registry,
            view: self.view.clone(),
            stamp: self.stamp,
            access: self.access,
            modes: self.modes.clone(),
            denied: self.denied.clone(),
            replay: self.replay.clone(),
        }
    }
    pub(crate) fn restore_view(&mut self, s: &Snapshot, old: &SelectionSet) -> Result<(), Failure> {
        let restored = old.restore(s, &self.view)?;
        self.stamp.epoch = self.next()?;
        self.stamp.version = s.version();
        self.view = restored;
        Ok(())
    }
    pub(crate) fn check_batch(&self, stamp: Stamp) -> Result<(), Failure> {
        if self.stamp != stamp {
            return Err(Failure::Stale);
        }
        let a = self.access;
        if a.disabled
            || a.read_only
            || !a.read
            || !a.write
            || !a.interact
            || !self.denied.is_empty()
        {
            return Err(Failure::Denied);
        }
        Ok(())
    }
    /// Bind an existing checked view. Each instance gets a fresh incarnation.
    pub fn new(
        registry: &'r Registry,
        view: SelectionSet,
        access: Access,
    ) -> Result<Self, Failure> {
        use std::sync::atomic::AtomicU64;
        static NEXT: AtomicU64 = AtomicU64::new(1);
        #[allow(deprecated)]
        let id = NEXT
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |x| x.checked_add(1))
            .map_err(|_| Failure::Limit)?;
        Ok(Self {
            registry,
            stamp: Stamp {
                version: view.version(),
                view: id,
                epoch: 0,
            },
            view,
            access,
            modes: Vec::new(),
            denied: Default::default(),
            replay: replay::State::default(),
        })
    }
    /// Current immutable interaction state.
    pub fn view(&self) -> &SelectionSet {
        &self.view
    }
    /// Interaction mode for input resolution.
    pub fn mode(&self) -> Mode {
        self.modes.last().copied().unwrap_or(Mode::Conventional)
    }
    /// Capture before dispatch or sending work to a provider.
    pub fn stamp(&self) -> Stamp {
        self.stamp
    }
    fn next(&self) -> Result<u64, Failure> {
        self.stamp.epoch.checked_add(1).ok_or(Failure::Limit)
    }
    /// Revoke pending tickets on every host policy refresh.
    pub fn policy(&mut self, access: Access) -> Result<(), Failure> {
        self.stamp.epoch = self.next()?;
        self.access = access;
        Ok(())
    }
    /// Apply a mandatory host restriction to all routes including playback.
    pub fn restrict(&mut self, id: &str, blocked: bool) -> Result<(), Failure> {
        let name = self.registry.lookup(id)?.id;
        self.stamp.epoch = self.next()?;
        if blocked {
            self.denied.insert(name);
        } else {
            self.denied.remove(name);
        }
        Ok(())
    }
    /// Follow an external write through the exact paired snapshots.
    pub fn remap(
        &mut self,
        before: &Snapshot,
        after: &Snapshot,
        changes: &ChangeSet,
    ) -> Result<(), Failure> {
        let epoch = self.next()?;
        self.view.remap(before, after, changes)?;
        self.stamp.epoch = epoch;
        self.stamp.version = after.version();
        Ok(())
    }
    fn authorize(
        &self,
        s: &Snapshot,
        source: Source,
        def: &Definition,
        base: Stamp,
    ) -> Result<(), Failure> {
        self.availability(source, def)?;
        if base != self.stamp || s.version() != base.version {
            return Err(Failure::Stale);
        }
        Ok(())
    }
    /// Filter discovery and key candidates against the current view and grants.
    /// Preparation and execution additionally check the actual snapshot.
    pub fn availability(&self, source: Source, def: &Definition) -> Result<(), Failure> {
        if matches!(source, Source::Extension | Source::Agent) || self.denied.contains(def.id) {
            return Err(Failure::Denied);
        }
        let a = self.access;
        if a.disabled {
            return Err(Failure::Disabled);
        }
        if !a.interact || !a.read || (def.effect() == Effect::Edit && !a.write) {
            return Err(Failure::Denied);
        }
        if a.read_only && def.effect() == Effect::Edit {
            return Err(Failure::Unavailable);
        }
        if matches!(def.op, Op::Remove) && self.view.cursors().len() == 1 {
            return Err(Failure::Unavailable);
        }
        if matches!(def.op, Op::Exit) && self.modes.is_empty() {
            return Err(Failure::Transition);
        }
        if matches!(def.op, Op::Replace)
            && self
                .view
                .cursors()
                .iter()
                .any(|c| c.selection.range().is_empty())
        {
            return Err(Failure::Unavailable);
        }
        Ok(())
    }
    /// Side-effect-free admission. Coordinate and target checks follow in execution.
    pub fn prepare<'a>(
        &self,
        s: &Snapshot,
        source: Source,
        request: Request<'a>,
    ) -> Result<Plan<'a>, Failure> {
        let c = request.call;
        let def = self.registry.lookup(c.id)?;
        def.validate(c.major, c.arg, c.count)?;
        self.authorize(s, source, def, request.base)?;
        Ok(Plan {
            request,
            source,
            def,
        })
    }
    /// Capture fresh context for a local synchronous action.
    pub fn dispatch(
        &mut self,
        b: &mut TextBuffer,
        source: Source,
        call: Call<'_>,
        budget: &Budget,
    ) -> Result<Receipt, Failure> {
        let plan = self.prepare(
            b.view(),
            source,
            Request {
                base: self.stamp,
                call,
            },
        )?;
        self.apply(b, plan, budget)
    }
    /// Reauthorize a previously prepared request against the current writer.
    pub fn apply(
        &mut self,
        b: &mut TextBuffer,
        plan: Plan<'_>,
        budget: &Budget,
    ) -> Result<Receipt, Failure> {
        self.run(b, plan, budget, false)
    }
    fn run(
        &mut self,
        b: &mut TextBuffer,
        plan: Plan<'_>,
        budget: &Budget,
        playback: bool,
    ) -> Result<Receipt, Failure> {
        let Plan {
            request,
            source,
            def,
        } = plan;
        if matches!(def.op, Op::Travel(_) | Op::Host(_)) {
            return Err(Failure::Unavailable);
        }
        self.authorize(b.view(), source, def, request.base)?;
        budget.check()?;
        let epoch = self.next()?;
        let step = self.replay.start(def, request.call.count, playback)?;
        let (changed, history) = self.perform(b, def.op, request.call, budget)?;
        if changed {
            self.stamp.epoch = epoch;
            self.stamp.version = b.version()
        }
        self.replay
            .success(def, step, changed, history.is_some(), playback);
        Ok(Receipt {
            id: def.id,
            source,
            changed,
            state: self.stamp,
            history,
            playback,
        })
    }
}
