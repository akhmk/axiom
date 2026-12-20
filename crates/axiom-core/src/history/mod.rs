//! Single-owner, branching document history. The host alone holds this facade.
//! Navigation is a checked command. Maintenance is a separate host authority.
mod codec;
mod patch;
pub mod store;
mod travel;

use crate::{
    ChangeSet, Edit, Snapshot, TextBuffer, Version,
    command::{Access, Arg, Budget, Call, Failure, Registry, Request, Session, Source, Stamp},
    cursor::{Cursor, SelectionSet},
};
use patch::Batch;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// History failures exclude document contents and paths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// At the oldest retained state.
    NoUndo,
    /// No preferred successor.
    NoRedo,
    /// View or node is missing.
    Unknown,
    /// Not a direct successor or valid ancestor.
    Branch,
    /// Different persistent identity.
    Identity,
    /// Content or generation mismatch.
    Conflict,
    /// Invalid record, patch or graph.
    Corrupt,
    /// Unsupported durable format.
    Schema,
    /// Storage permission missing.
    Disabled,
    /// Resource, counter or time bound.
    Limit,
    /// Group ownership or sequence mismatch.
    Group,
    /// Command or coordinate rejection.
    Command(Failure),
    /// Storage operation failed.
    Storage(std::io::ErrorKind),
}

impl From<Failure> for Fault {
    fn from(e: Failure) -> Self {
        Self::Command(e)
    }
}
impl From<crate::Error> for Fault {
    fn from(e: crate::Error) -> Self {
        Self::Command(e.into())
    }
}
impl From<std::io::Error> for Fault {
    fn from(e: std::io::Error) -> Self {
        Self::Storage(e.kind())
    }
}
impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "history: {self:?}")
    }
}
impl std::error::Error for Fault {}
/// Result from a controlled history transition.
pub type Result<T> = std::result::Result<T, Fault>;

/// Host-assigned opaque durable identity. Never derive this solely from a path.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Key {
    /// Independent workspace domain.
    pub workspace: u128,
    /// Stable file or untitled document identity.
    pub document: u128,
    /// History incarnation, changed for an unrelated replacement.
    pub history: u128,
}
/// Stable within one Key. Independent of live revisions.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct NodeId(pub u64);
/// Host-defined logical pane identity. Reuse only for the same pane.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct ViewId(pub u64);
/// Optional future coordination identifier. No cross-document undo implied.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TransactionId(pub u128);
/// Retention admission limits. Exceeding a limit rejects the edit before publication.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Limits {
    /// Estimated graph bytes excluding live and shared base roots.
    pub bytes: usize,
    /// Number of groups excluding the base.
    pub groups: usize,
    /// Maximum edits per undo group, up to 1024.
    pub steps: usize,
    /// Maximum gap in injected milliseconds for automatic typing groups.
    pub gap_ms: u64,
    /// Maximum elapsed milliseconds from the first edit of a group.
    pub span_ms: u64,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            bytes: 24 << 20,
            groups: 32_768,
            steps: 256,
            gap_ms: 750,
            span_ms: 10_000,
        }
    }
}
impl Limits {
    fn check(self) -> Result<Self> {
        if self.bytes > 1 << 30 || self.groups > 1_000_000 || !(1..=1024).contains(&self.steps) {
            return Err(Fault::Limit);
        }
        Ok(self)
    }
}
/// Host input stamp and monotonic time. Use a distinct explicit group for paste.
#[derive(Clone, Copy)]
pub struct Input {
    /// Invoking pane.
    pub view: ViewId,
    /// Captured before preparing this action.
    pub base: Stamp,
    /// Authenticated route.
    pub source: Source,
    /// Injected monotonic milliseconds for this session.
    pub millis: u64,
}
/// Read-only group summary. No historical text or invocation arguments.
#[derive(Clone, Copy, Debug)]
pub struct Info {
    /// Original command, or first command of an explicit group.
    pub command: &'static str,
    /// Host route at publication.
    pub source: Source,
    /// Original editing view.
    pub view: ViewId,
    /// Beginning of the group in session clock units.
    pub first: u64,
    /// Most recent edit in the same clock.
    pub last: u64,
    /// Optional coordination metadata.
    pub transaction: Option<TransactionId>,
    /// Number of effective batches.
    pub steps: usize,
}
#[derive(Clone)]
struct Entry {
    parent: NodeId,
    meta: Info,
    before: SelectionSet,
    after: SelectionSet,
    batches: Vec<Batch>,
}
impl Entry {
    fn cost(&self) -> usize {
        ENTRY_CHARGE
            + (self.before.cursors().len() + self.after.cursors().len()) * size_of::<Cursor>()
            + self.batches.capacity() * size_of::<Batch>()
            + self.batches.iter().map(Batch::cost).sum::<usize>()
    }
    fn fits(&self, time: u64, limits: Limits) -> bool {
        self.batches.len() < limits.steps
            && time >= self.meta.last
            && time - self.meta.first <= limits.span_ms
    }
}
const ENTRY_CHARGE: usize = size_of::<Vertex>() + size_of::<Entry>() + 2 * size_of::<usize>() + 128;
#[derive(Default)]
struct Vertex {
    body: Option<Arc<Entry>>,
    children: BTreeSet<NodeId>,
    selected: Option<NodeId>,
}
/// One terminal publication. Deltas are ordered for consumers following every step.
pub struct Outcome {
    /// Active group or retained base after success.
    pub position: NodeId,
    /// Published version. Each replayed batch consumes a fresh revision.
    pub version: Version,
    /// Effective text deltas. Empty for movement or a no-op.
    pub changes: Vec<ChangeSet>,
}
/// Sole live writer. No mutable session or buffer escapes.
pub struct Timeline<'r> {
    registry: &'r Registry,
    key: Key,
    buffer: TextBuffer,
    views: BTreeMap<ViewId, Session<'r>>,
    root: NodeId,
    checkpoint: Snapshot,
    nodes: BTreeMap<NodeId, Vertex>,
    current: NodeId,
    high: u64,
    limits: Limits,
    used: usize,
    continuous: Option<(ViewId, Stamp)>,
}
impl<'r> Timeline<'r> {
    /// Start at the current document. Supply Registry::with_history().
    pub fn new(
        registry: &'r Registry,
        key: Key,
        buffer: TextBuffer,
        limits: Limits,
    ) -> Result<Self> {
        if key.workspace == 0 || key.document == 0 || key.history == 0 {
            return Err(Fault::Identity);
        }
        registry.lookup("editor.history.undo")?;
        let root = NodeId(0);
        Ok(Self {
            registry,
            key,
            checkpoint: buffer.snapshot(),
            buffer,
            views: BTreeMap::new(),
            root,
            nodes: BTreeMap::from([(root, Vertex::default())]),
            current: root,
            high: 0,
            limits: limits.check()?,
            used: 0,
            continuous: None,
        })
    }
    /// Attach a checked view to the same buffer. At most 64 active panes.
    pub fn attach(&mut self, id: ViewId, set: SelectionSet, access: Access) -> Result<()> {
        if self.views.contains_key(&id) {
            return Err(Fault::Conflict);
        }
        if self.views.len() >= 64 {
            return Err(Fault::Limit);
        }
        self.snapshot().require(set.version())?;
        self.views
            .insert(id, Session::new(self.registry, set, access)?);
        Ok(())
    }
    /// Closing a pane leaves document history intact.
    pub fn close(&mut self, id: ViewId) -> Result<()> {
        self.views.remove(&id).ok_or(Fault::Unknown)?;
        self.boundary();
        Ok(())
    }
    /// Inspect interaction state or prepare stamped input.
    pub fn view(&self, id: ViewId) -> Result<&Session<'r>> {
        self.views.get(&id).ok_or(Fault::Unknown)
    }
    /// Refresh the effective host policy and revoke pending plans.
    pub fn policy(&mut self, id: ViewId, access: Access) -> Result<()> {
        self.views
            .get_mut(&id)
            .ok_or(Fault::Unknown)?
            .policy(access)?;
        self.boundary();
        Ok(())
    }
    /// Block or unblock a command through the same host policy as Phase 07.
    pub fn restrict(&mut self, id: ViewId, name: &str, blocked: bool) -> Result<()> {
        self.views
            .get_mut(&id)
            .ok_or(Fault::Unknown)?
            .restrict(name, blocked)?;
        self.boundary();
        Ok(())
    }
    /// Read the current immutable root.
    pub fn snapshot(&self) -> &Snapshot {
        self.buffer.view()
    }
    /// Enumerate open view identities for a protected session checkpoint.
    pub fn panes(&self) -> impl Iterator<Item = ViewId> + '_ {
        self.views.keys().copied()
    }
    /// Oldest retained node.
    pub fn root(&self) -> NodeId {
        self.root
    }
    /// Active state, independent from revision number.
    pub fn current(&self) -> NodeId {
        self.current
    }
    /// Estimated retained graph cost.
    pub fn bytes(&self) -> usize {
        self.used
    }
    /// Number of retained groups across all branches.
    pub fn groups(&self) -> usize {
        self.nodes.len() - 1
    }
    /// Inspect one node. The checkpoint has no incoming edit.
    pub fn info(&self, id: NodeId) -> Result<Option<Info>> {
        Ok(self.vertex(id)?.body.as_ref().map(|e| e.meta))
    }
    fn vertex(&self, id: NodeId) -> Result<&Vertex> {
        self.nodes.get(&id).ok_or(Fault::Unknown)
    }
    fn entry(&self, id: NodeId) -> Result<&Entry> {
        self.vertex(id)?.body.as_deref().ok_or(Fault::NoUndo)
    }
    /// Parent of a retained group.
    pub fn parent(&self, id: NodeId) -> Result<Option<NodeId>> {
        Ok(self.vertex(id)?.body.as_ref().map(|e| e.parent))
    }
    /// Lazy, ordered enumeration. Use take to bound large responses.
    pub fn children(&self, id: NodeId) -> Result<impl Iterator<Item = NodeId> + '_> {
        Ok(self.vertex(id)?.children.iter().copied())
    }
    /// Whether there is a previous state.
    pub fn can_undo(&self) -> bool {
        self.current != self.root
    }
    /// Selected redo state. Last visited or created child wins.
    pub fn redo_target(&self) -> Option<NodeId> {
        self.nodes.get(&self.current)?.selected
    }
    /// End continuous typing without changing document data.
    pub fn boundary(&mut self) {
        self.continuous = None
    }
    /// Set lower limits only after acknowledged pruning.
    pub fn limits(&mut self, limits: Limits) -> Result<()> {
        if self.used > limits.bytes
            || self.groups() > limits.groups
            || self
                .nodes
                .values()
                .filter_map(|v| v.body.as_ref())
                .any(|e| e.meta.steps > limits.steps)
        {
            return Err(Fault::Limit);
        }
        self.limits = limits.check()?;
        self.boundary();
        Ok(())
    }
    fn stages(&self) -> BTreeMap<ViewId, Session<'r>> {
        self.views.iter().map(|(k, v)| (*k, v.stage())).collect()
    }
    fn outcome(&self, changes: Vec<ChangeSet>) -> Outcome {
        Outcome {
            position: self.current,
            version: self.buffer.version(),
            changes,
        }
    }
    /// Prepare and execute one ordinary command or a history command.
    pub fn execute(&mut self, input: Input, c: Call<'_>, budget: &Budget) -> Result<Outcome> {
        self.command(input, c, budget, None)
    }
    fn command(
        &mut self,
        input: Input,
        c: Call<'_>,
        budget: &Budget,
        explicit: Option<(Option<NodeId>, Option<TransactionId>)>,
    ) -> Result<Outcome> {
        let active = self.view(input.view)?;
        let plan = active.prepare(
            self.snapshot(),
            input.source,
            Request {
                base: input.base,
                call: c,
            },
        )?;
        budget.check()?;
        if let Some(redo) = plan.travel() {
            if explicit.is_some() {
                return Err(Fault::Group);
            }
            let target = if redo {
                self.redo_target().ok_or(Fault::NoRedo)?
            } else {
                self.entry(self.current)?.parent
            };
            return self.navigate(input, target, budget);
        }
        let typing = explicit.is_none()
            && active
                .view()
                .cursors()
                .iter()
                .all(|c| c.selection.range().is_empty())
            && match (c.id, c.arg) {
                ("editor.text.insert", Arg::Text(s)) => {
                    c.count == 1 && s.chars().count() == 1 && s.starts_with(char::is_alphanumeric)
                }
                ("editor.text.delete_backward" | "editor.text.delete_forward", _) => c.count == 1,
                _ => false,
            };
        let mut views = self.stages();
        let mut trial = self.buffer.stage();
        let event = views
            .get_mut(&input.view)
            .ok_or(Fault::Unknown)?
            .apply(&mut trial, plan, budget)?;
        let Some(history) = event.history else {
            self.views = views;
            self.boundary();
            return Ok(self.outcome(Vec::new()));
        };
        let join = if let Some((node, _)) = explicit {
            node.is_some()
        } else {
            typing
                && self.continuous == Some((input.view, input.base))
                && self.vertex(self.current)?.body.as_ref().is_some_and(|e| {
                    e.meta.command == event.id
                        && e.meta.source == input.source
                        && e.fits(input.millis, self.limits)
                        && input.millis - e.meta.last <= self.limits.gap_ms
                        && e.after == history.before
                })
        };
        let staged = Staged {
            trial,
            views,
            delta: history.delta,
        };
        let tx = explicit.and_then(|v| v.1);
        self.publish(
            input,
            staged,
            event.id,
            Grouping { join, typing, tx },
            budget,
        )
    }
    /// Host-only prevalidated batch for whole-document and arbitrary span edits.
    /// Fails closed under any per-command restrictions. Never expose to remote callers.
    pub fn batch(
        &mut self,
        view: ViewId,
        base: Stamp,
        millis: u64,
        edits: &[Edit<'_>],
        budget: &Budget,
    ) -> Result<Outcome> {
        self.view(view)?.check_batch(base)?;
        budget.check()?;
        let mut trial = self.buffer.stage();
        let delta = trial.apply_edits(base.version(), edits)?;
        if delta.changes().is_empty() {
            self.boundary();
            return Ok(self.outcome(Vec::new()));
        }
        self.publish(
            Input {
                view,
                base,
                millis,
                source: Source::Internal,
            },
            Staged {
                trial,
                views: self.stages(),
                delta,
            },
            "host.batch",
            Grouping {
                join: false,
                typing: false,
                tx: None,
            },
            budget,
        )
    }
    fn publish(
        &mut self,
        input: Input,
        staged: Staged<'r>,
        command: &'static str,
        group: Grouping,
        budget: &Budget,
    ) -> Result<Outcome> {
        let Staged {
            mut trial,
            mut views,
            mut delta,
        } = staged;
        let mut step = Batch::capture(self.snapshot(), trial.view(), &delta)?;
        // Adjacent replacements can cancel only after inverse seams are
        // joined. Never record a group that the buffer would ignore on replay.
        let count = step.0.len();
        step.0.retain(|p| p.removed != p.inserted);
        let host = command == "host.batch";
        if step.0.is_empty() {
            budget.check()?;
            self.boundary();
            return Ok(self.outcome(Vec::new()));
        }
        if host && step.0.len() != count {
            // Map all views only through the effective replacements.
            trial = self.buffer.stage();
            delta = step.replay(&mut trial, true)?;
        }
        for (id, session) in &mut views {
            if host || *id != input.view {
                session.remap(self.snapshot(), trial.view(), &delta)?
            }
        }
        let acting = views.get(&input.view).ok_or(Fault::Unknown)?;
        let after = acting.view().clone();
        let stamp = acting.stamp();
        let now = input.millis;
        let active = self.current;
        budget.check()?;
        if group.join {
            let e = self.entry(active)?;
            if !e.fits(now, self.limits)
                || e.meta.view != input.view
                || e.meta.source != input.source
                || !self.vertex(active)?.children.is_empty()
            {
                return Err(Fault::Group);
            }
            // Account only for the increment. A full rescan and a fresh vector
            // per key make continuous typing quadratic in the group length.
            // Only the current typing group can change while a storage reader
            // retains it. Recalculate capacities if cloning shrinks a vector.
            let shared = self
                .vertex(active)?
                .body
                .as_ref()
                .is_some_and(|v| Arc::strong_count(v) > 1);
            let duplicate = shared.then(|| e.clone());
            let initial = duplicate
                .as_ref()
                .map_or(self.used, |copy| self.used - e.cost() + copy.cost());
            let e = duplicate.as_ref().unwrap_or(e);
            let cap = e.batches.capacity();
            let grow = (cap == e.batches.len())
                .then(|| Vec::with_capacity((cap * 2).min(self.limits.steps)));
            let extra = grow.as_ref().map_or(0, |v| v.capacity() - cap);
            let used = initial - size_of_val(e.after.cursors())
                + size_of_val(after.cursors())
                + extra * size_of::<Batch>()
                + step.cost();
            if used > self.limits.bytes {
                return Err(Fault::Limit);
            }
            let e = self
                .nodes
                .get_mut(&active)
                .and_then(|v| v.body.as_mut())
                .ok_or(Fault::Corrupt)?;
            if let Some(copy) = duplicate {
                *e = Arc::new(copy)
            }
            let e = Arc::get_mut(e).ok_or(Fault::Corrupt)?;
            if let Some(mut larger) = grow {
                larger.append(&mut e.batches);
                e.batches = larger;
            }
            e.batches.push(step);
            e.after = after;
            e.meta.steps += 1;
            e.meta.last = now;
            self.used = used;
        } else {
            if self.groups() >= self.limits.groups {
                return Err(Fault::Limit);
            }
            let id = NodeId(self.high.checked_add(1).ok_or(Fault::Limit)?);
            let e = Entry {
                parent: active,
                meta: Info {
                    command,
                    source: input.source,
                    view: input.view,
                    first: now,
                    last: now,
                    steps: 1,
                    transaction: group.tx,
                },
                before: self.view(input.view)?.view().clone(),
                after,
                batches: vec![step],
            };
            let used = self.used + e.cost();
            if used > self.limits.bytes {
                return Err(Fault::Limit);
            }
            let parent = self.nodes.get_mut(&active).ok_or(Fault::Corrupt)?;
            parent.children.insert(id);
            parent.selected = Some(id);
            self.nodes.insert(
                id,
                Vertex {
                    body: Some(Arc::new(e)),
                    ..Default::default()
                },
            );
            self.current = id;
            self.high = id.0;
            self.used = used;
        }
        self.continuous = group.typing.then_some((input.view, stamp));
        self.buffer = trial;
        self.views = views;
        Ok(self.outcome(vec![delta]))
    }
    /// Replay validated relative commands as one undo group. Report each
    /// committed step immediately. An error leaves that prefix undoable.
    pub fn play(
        &mut self,
        input: Input,
        recording: &crate::command::Macro,
        budget: &Budget,
        mut emit: impl FnMut(Outcome),
    ) -> Result<Option<NodeId>> {
        if self.view(input.view)?.stamp() != input.base {
            return Err(Failure::Stale.into());
        }
        let mut group = self.begin(input.view, input.source, None)?;
        for step in recording.steps() {
            emit(group.append(input.millis, step.call(), budget)?);
        }
        Ok(group.finish())
    }
    /// Own a non-nestable series of commands. Closing never undoes published edits.
    pub fn begin(
        &mut self,
        view: ViewId,
        source: Source,
        tx: Option<TransactionId>,
    ) -> Result<Group<'_, 'r>> {
        let original = self.view(view)?.stamp();
        self.boundary();
        Ok(Group {
            owner: self,
            view,
            source,
            tx,
            original,
            node: None,
            failed: false,
        })
    }
}
struct Staged<'r> {
    trial: TextBuffer,
    views: BTreeMap<ViewId, Session<'r>>,
    delta: ChangeSet,
}
struct Grouping {
    join: bool,
    typing: bool,
    tx: Option<TransactionId>,
}
/// Exclusive group scope. A failed append seals the committed prefix.
pub struct Group<'a, 'r> {
    owner: &'a mut Timeline<'r>,
    view: ViewId,
    source: Source,
    tx: Option<TransactionId>,
    original: Stamp,
    node: Option<NodeId>,
    failed: bool,
}
impl Group<'_, '_> {
    /// Resolve the next relative command in this scope.
    pub fn append(&mut self, millis: u64, call: Call<'_>, budget: &Budget) -> Result<Outcome> {
        if self.failed {
            return Err(Fault::Group);
        }
        let base = self.owner.view(self.view)?.stamp();
        if base != self.original && matches!(call.arg, Arg::At(_) | Arg::Id(_) | Arg::Position(_)) {
            self.failed = true;
            return Err(Failure::Stale.into());
        }
        let result = self.owner.command(
            Input {
                view: self.view,
                source: self.source,
                base,
                millis,
            },
            call,
            budget,
            Some((self.node, self.tx)),
        );
        match &result {
            Ok(o) if !o.changes.is_empty() => self.node = Some(o.position),
            Err(_) => self.failed = true,
            _ => {}
        }
        result
    }
    /// Return the committed group ID or None for an empty group.
    pub fn finish(self) -> Option<NodeId> {
        self.node
    }
    /// Stop recording. A published prefix remains a valid undo group.
    pub fn abort(self) -> Option<NodeId> {
        self.node
    }
}
