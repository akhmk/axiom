//! Foreground adapter. Only this owner can apply receipts or run commands.
use super::*;
use crate::{
    AutoSave, Encoding, Events, External, Grant, Preview, Privacy, Revision, Route, Snapshot,
    Target, TextBuffer, Vault, Watcher, Workspace, disk, vault::Capture,
};
use axiom_core::{
    Version,
    command::{Arg, Budget, Call},
    history::{Fault, Input, Outcome, store::Thresholds},
};
use std::path::PathBuf;

/// Fully decoded read bound to its original owner and policy.
pub struct Loaded {
    scope: Scope,
    epoch: u64,
    path: PathBuf,
    buffer: TextBuffer,
    encoding: Encoding,
    revision: Revision,
    grant: Grant,
}
/// A pure result with the exact source context. The payload stays private until checked.
pub struct Answer<T> {
    scope: Scope,
    epoch: u64,
    document: DocumentId,
    input: Input,
    config: u64,
    value: T,
}
/// Captured read-only directory and backing observations.
pub struct Scan {
    flight: Arc<()>,
    scope: Scope,
    epoch: u64,
    observations: Vec<(DocumentId, Option<Revision>, External)>,
    entries: usize,
}
/// Explicit checkpoint cause.
#[derive(Clone, Copy)]
pub enum Trigger {
    /// Test delay, touched bytes and edit count on the host clock.
    Timer(Thresholds),
    /// Session or history barrier, including clean state.
    Explicit,
    /// Final checkpoint after input stops.
    Shutdown,
}
/// Tracked write completion.
pub enum Receipt {
    /// Current-path save. Later edits may still be dirty.
    Saved(DocumentId, Revision),
    /// Synchronized draft, views and optionally history.
    Protected(Preview),
}
struct Saving {
    id: DocumentId,
    token: u128,
    text: Snapshot,
    encoding: Encoding,
    task: Handle<Revision>,
}
struct Protecting {
    task: Handle<Preview>,
    captured: Vec<(DocumentId, Version)>,
    changed: bool,
    finalizing: bool,
}
/// One editor owner. Call poll regularly and handle each error before retry.
/// No mutable workspace reference escapes while a durable operation is outstanding.
#[must_use]
pub struct Host<'a, 'r> {
    live: Arc<AtomicBool>,
    rt: &'a Runtime,
    scope: Scope,
    epoch: u64,
    workspace: &'a mut Workspace<'r>,
    vault: Option<Arc<Mutex<Vault>>>,
    saving: Option<Saving>,
    protecting: Option<Protecting>,
    watcher: Watcher,
    scan: Weak<()>,
    rescan: bool,
    closed: bool,
}
impl Runtime {
    /// Bind a live workspace and optional exclusively opened session vault.
    pub fn host<'a, 'r>(
        &'a self,
        workspace: &'a mut Workspace<'r>,
        vault: Option<Vault>,
    ) -> Result<Host<'a, 'r>> {
        if workspace.restricted {
            return Err(Error::Denied.into());
        }
        let (scope, live) = self.register(workspace.id)?;
        Ok(Host {
            live,
            rt: self,
            scope,
            workspace,
            epoch: 0,
            vault: vault.map(|v| Arc::new(Mutex::new(v))),
            saving: None,
            protecting: None,
            watcher: Watcher::default(),
            scan: Weak::new(),
            rescan: false,
            closed: false,
        })
    }
}
impl<'a, 'r> Host<'a, 'r> {
    /// Read the foreground state.
    pub fn workspace(&self) -> &Workspace<'r> {
        self.workspace
    }
    /// Registration for host-owned tasks.
    pub fn scope(&self) -> Scope {
        self.scope
    }
    fn live(&self) -> Result<()> {
        if self.closed
            || self.workspace.restricted
            || !self.live.load(std::sync::atomic::Ordering::Acquire)
        {
            return Err(Failure::Owner);
        }
        Ok(())
    }
    /// Policy or file lifecycle changes require quiescent writes. Invalidate prior reads.
    pub fn exclusive(&mut self) -> Result<&mut Workspace<'r>> {
        self.live()?;
        if self.busy() {
            return Err(Error::Busy.into());
        }
        self.epoch = self.epoch.checked_add(1).ok_or(Failure::Invalid)?;
        self.rt.cancel_reads(self.scope);
        self.rescan = true;
        Ok(self.workspace)
    }
    /// Dispatch immediately on the owning thread, including while writes run.
    pub fn execute(
        &mut self,
        id: DocumentId,
        i: Input,
        call: Call<'_>,
        budget: &Budget,
    ) -> Result<Outcome> {
        self.live()?;
        if self.protecting.as_ref().is_some_and(|p| p.finalizing) {
            return Err(Failure::Stopping);
        }
        let out = self.workspace.execute(id, i, call, budget)?;
        if let Some(p) = &mut self.protecting {
            p.changed |= !out.changes.is_empty()
        }
        Ok(out)
    }
    /// Offload read, decoding and both digest checks. Pass an explicitly approved absolute path.
    pub fn load(
        &self,
        g: Grant,
        path: PathBuf,
        encoding: Option<Encoding>,
        deadline: Option<Instant>,
    ) -> Result<Handle<Loaded>> {
        self.live()?;
        self.workspace.admit(g, "document.open", false)?;
        let (scope, epoch) = (self.scope, self.epoch);
        let mut r = Request::new(scope, Priority::User);
        let raw = (self.rt.shared.limits.bytes / 4).min(128 << 20);
        r.bytes = raw * 3;
        r.deadline = deadline;
        self.rt.read(r, move |ctx| {
            g.check(false)?;
            ctx.check()?;
            let loaded = disk::load_limit(&path, encoding, raw as u64, |done, total| {
                ctx.check().map_err(|_| Error::Cancelled)?;
                // The raw admission limit above is at most 128 MiB per pass.
                ctx.progress(done as u32, Some(total as u32));
                Ok(())
            });
            ctx.check()?;
            let (buffer, encoding, revision) = loaded?;
            Ok(Loaded {
                scope,
                epoch,
                path,
                buffer,
                encoding,
                revision,
                grant: g,
            })
        })
    }
    /// Reauthorize a read at delivery. No implicit grant transfer on a duplicate open.
    pub fn install(&mut self, g: Grant, read: Loaded) -> Result<DocumentId> {
        self.live()?;
        if self.busy() {
            return Err(Error::Busy.into());
        }
        self.workspace.admit(g, "document.open", false)?;
        if read.scope != self.scope || read.epoch != self.epoch {
            return Err(self.rt.stale());
        }
        if read.grant.source != g.source || read.grant.access != g.access {
            return Err(Error::Denied.into());
        }
        if let Some(id) = self.workspace.find(&read.path, Some(read.revision.id)) {
            if self.workspace.get(id)?.base() != Some(&read.revision) {
                return Err(Error::Conflict.into());
            }
            self.workspace.activate(id)?;
            return Ok(id);
        }
        Ok(self.workspace.insert(
            g,
            read.buffer,
            Some(read.path),
            Some(read.revision),
            read.encoding,
        )?)
    }
    /// Submit pure computation for a later editor.text.insert. No mutation grant crosses threads.
    pub fn prepare_insert(
        &self,
        id: DocumentId,
        i: Input,
        config: u64,
        deadline: Option<Instant>,
        f: impl FnOnce(&Snapshot, &Context<'_>) -> Result<String> + Send + 'static,
    ) -> Result<Handle<Answer<String>>> {
        self.live()?;
        let t = self.workspace.get(id)?.history();
        let view = t.view(i.view).map_err(Error::from)?;
        if view.stamp() != i.base || i.base.version() != t.snapshot().version() {
            return Err(self.rt.stale());
        }
        let definition = self
            .workspace
            .registry
            .lookup("editor.text.insert")
            .map_err(Fault::from)
            .map_err(Error::from)?;
        view.availability(i.source, definition)
            .map_err(Fault::from)
            .map_err(Error::from)?;
        let snap = t.snapshot().clone();
        let (scope, epoch) = (self.scope, self.epoch);
        let mut r = Request::new(scope, Priority::User);
        r.document = Some(id);
        r.deadline = deadline;
        r.snapshot = snap.len_bytes();
        r.bytes = r.snapshot + (4 << 20);
        self.rt.cpu(r, move |ctx| {
            let value = f(&snap, ctx)?;
            if value.len() > 4 << 20 {
                return Err(Failure::Memory);
            }
            Ok(Answer {
                scope,
                epoch,
                document: id,
                input: i,
                config,
                value,
            })
        })
    }
    /// Check grant, exact stamp and configuration again through normal dispatch.
    pub fn apply_insert(
        &mut self,
        a: Answer<String>,
        config: u64,
        budget: &Budget,
    ) -> Result<Outcome> {
        self.live()?;
        if a.scope != self.scope
            || a.epoch != self.epoch
            || a.config != config
            || self
                .workspace
                .get(a.document)
                .ok()
                .and_then(|d| d.history().view(a.input.view).ok())
                .map(|v| v.stamp())
                != Some(a.input.base)
        {
            return Err(self.rt.stale());
        }
        self.execute(
            a.document,
            a.input,
            Call {
                arg: Arg::Text(&a.value),
                ..Call::new("editor.text.insert")
            },
            budget,
        )
    }
    /// An admitted save or checkpoint must be drained even on error.
    pub fn busy(&self) -> bool {
        self.saving.is_some() || self.protecting.is_some()
    }
    /// Cancel before the worker enters the irreversible stage. False requires draining the outcome.
    pub fn cancel_write(&self) -> bool {
        self.saving.as_ref().is_some_and(|s| s.task.cancel())
            || self.protecting.as_ref().is_some_and(|p| p.task.cancel())
    }
    /// Current-path save only. Save As and exports retain their explicit Phase 09 approval path.
    pub fn save(
        &mut self,
        g: Grant,
        id: DocumentId,
        i: Input,
        deadline: Option<Instant>,
    ) -> Result<TaskId> {
        self.schedule_save(g, id, i, Target::Current, deadline)
    }
    /// Create a fresh destination. Existing paths are rejected. Bind the
    /// document only after a successful ordered storage receipt.
    pub fn save_as_new(
        &mut self,
        g: Grant,
        id: DocumentId,
        i: Input,
        path: &std::path::Path,
    ) -> Result<TaskId> {
        self.schedule_save(g, id, i, Target::As(path, None), None)
    }
    fn schedule_save(
        &mut self,
        g: Grant,
        id: DocumentId,
        i: Input,
        target: Target<'_>,
        deadline: Option<Instant>,
    ) -> Result<TaskId> {
        self.live()?;
        if self.busy() {
            return Err(Error::Busy.into());
        }
        let plan = self.workspace.reserve(g, id, i, target, false)?;
        let (token, text, encoding) = (plan.token, plan.snapshot.clone(), plan.format);
        let mut r = Request::new(self.scope, Priority::User);
        r.document = Some(id);
        r.deadline = deadline;
        r.snapshot = text.len_bytes();
        r.bytes = r.snapshot + (256 << 10);
        let task = match self.rt.enqueue(Lane::Storage, r, move |ctx| {
            g.check(true)?;
            plan.verify()?;
            ctx.commit()?;
            plan.commit().map_err(Into::into)
        }) {
            Ok(h) => h,
            Err(e) => {
                self.workspace.cancel(id)?;
                return Err(e);
            }
        };
        let task_id = task.id();
        if let Some(d) = self.workspace.docs.get_mut(&id) {
            d.t.boundary()
        }
        self.saving = Some(Saving {
            id,
            token,
            text,
            encoding,
            task,
        });
        Ok(task_id)
    }
    /// Drive from monotonic host ticks. New edits move the idle deadline. No implicit retry after error.
    pub fn auto_save(
        &mut self,
        g: Grant,
        id: DocumentId,
        i: Input,
        policy: AutoSave,
        event: bool,
    ) -> Result<Option<TaskId>> {
        self.live()?;
        if !self.workspace.get(id)?.due(policy, i.millis, event) {
            return Ok(None);
        }
        self.save(g, id, i, None).map(Some)
    }
    /// Apply independent recovery thresholds or force a session barrier. A refusal leaves all changes due.
    pub fn checkpoint(
        &mut self,
        p: Privacy,
        ms: u64,
        unix_seconds: u64,
        cause: Trigger,
    ) -> Result<Option<TaskId>> {
        self.live()?;
        if let Trigger::Timer(l) = cause {
            if !self.workspace.schedule.due(ms, l, false) {
                return Ok(None);
            }
        }
        if self.busy() {
            return Err(Error::Busy.into());
        }
        let vault = self.vault.as_ref().ok_or(Error::Denied)?.clone();
        let finalizing = matches!(cause, Trigger::Shutdown);
        let mut r = Request::new(self.scope, Priority::User);
        r.bytes = p.cap()?;
        let mut captured = Vec::new();
        for (&id, d) in &self.workspace.docs {
            if d.excluded {
                continue;
            }
            let s = d.history().snapshot();
            captured.push((id, s.version()));
            r.snapshot = r.snapshot.saturating_add(s.len_bytes());
            if p.history {
                r.bytes = r.bytes.saturating_add(d.history().bytes())
            }
        }
        r.bytes = r.bytes.saturating_add(r.snapshot);
        if r.bytes > self.rt.shared.limits.bytes {
            return Err(Failure::Memory);
        }
        let image = Capture::new(self.workspace, p)?;
        let task = self.rt.enqueue(Lane::Storage, r, move |ctx| {
            let mut v = vault.try_lock().map_err(|_| Failure::Worker)?;
            ctx.commit()?;
            Ok(v.persist(image, unix_seconds, finalizing)?)
        })?;
        let id = task.id();
        self.protecting = Some(Protecting {
            task,
            captured,
            changed: false,
            finalizing,
        });
        Ok(Some(id))
    }
    /// Nonblocking completion pump. Only captured generations can become saved or protected.
    pub fn poll(&mut self, ms: u64) -> Result<Option<Receipt>> {
        if let Some(s) = &self.saving {
            let Some(report) = s.task.poll()? else {
                return Ok(None);
            };
            let s = self.saving.take().ok_or(Failure::Invalid)?;
            let d = self.workspace.docs.get_mut(&s.id).ok_or(Failure::Stale)?;
            if d.pending.as_ref().map(|x| x.0) != Some(s.token) {
                return Err(Failure::Stale);
            }
            let (_, path) = d.pending.take().ok_or(Failure::Stale)?;
            let revision = match report.result {
                Ok(r) => r,
                Err(e) => {
                    if d.path() == Some(&path)
                        && !matches!(e, Failure::Cancelled | Failure::Timeout)
                    {
                        d.external = External::Unknown
                    }
                    return Err(e);
                }
            };
            d.path = Some(path);
            d.base = Some(revision.clone());
            d.saved = Some(s.text);
            d.saved_format = s.encoding;
            d.external = External::Current;
            d.observe_allowed = true;
            d.protected = None;
            self.workspace.schedule.changed(ms, 0);
            return Ok(Some(Receipt::Saved(s.id, revision)));
        }
        if let Some(c) = &self.protecting {
            let Some(report) = c.task.poll()? else {
                return Ok(None);
            };
            let c = self.protecting.take().ok_or(Failure::Invalid)?;
            let info = report.result?;
            self.workspace.generation = info.generation;
            for (id, v) in c.captured {
                if let Some(d) = self.workspace.docs.get_mut(&id) {
                    d.protected = Some(v)
                }
            }
            if !c.changed {
                self.workspace.schedule = Default::default()
            }
            self.closed = c.finalizing;
            return Ok(Some(Receipt::Protected(info)));
        }
        Ok(None)
    }
    /// Feed path hints only. Overflow is sticky until successful reconciliation.
    pub fn hint(&mut self, route: Route, ms: u64) {
        self.watcher.hint(route, ms)
    }
    /// Poll on a timer. Any loss, error or rejected scan forces a subsequent full reconciliation.
    pub fn reconcile(&mut self, g: Grant, ms: u64, force: bool) -> Result<Option<Handle<Scan>>> {
        self.live()?;
        self.workspace.admit(g, "document.open", false)?;
        if self.scan.upgrade().is_some() {
            return Ok(None);
        }
        let events = self.watcher.drain(ms);
        if !force && !self.rescan && matches!(events,Events::Changed(ref v) if v.is_empty()) {
            return Ok(None);
        }
        self.rescan = true;
        if self.busy() {
            return Err(Error::Busy.into());
        }
        let (scope, epoch) = (self.scope, self.epoch);
        let roots = self.workspace.roots.clone();
        let flight = Arc::new(());
        self.scan = Arc::downgrade(&flight);
        let paths: Vec<_> = self
            .workspace
            .docs
            .iter()
            .filter(|(_, d)| d.observe_allowed)
            .filter_map(|(&k, d)| Some((k, d.path.clone()?, d.base.clone())))
            .collect();
        let mut r = Request::new(scope, Priority::Background);
        r.latest = Some(Key(u64::MAX));
        r.bytes = 4 << 20;
        self.rt
            .read(r, move |ctx| {
                g.check(false)?;
                let mut entries = 0;
                for (root, _) in roots.iter() {
                    let mut walk = roots.walk(root, true, true, 8192)?;
                    while walk.step(|| ctx.check().is_err())?.is_some() {
                        entries += 1;
                        if entries > 8192 {
                            return Err(Error::Limit.into());
                        }
                    }
                }
                let mut observations = vec![];
                for (id, path, base) in paths {
                    ctx.check()?;
                    let external =
                        crate::documents::compare_revision(&base, crate::revision(&path))?;
                    observations.push((id, base, external));
                }
                Ok(Scan {
                    flight,
                    scope,
                    epoch,
                    observations,
                    entries,
                })
            })
            .map(Some)
    }
    /// Revalidate all observed preconditions before updating external flags.
    pub fn accept_scan(&mut self, g: Grant, scan: Scan) -> Result<usize> {
        self.live()?;
        self.workspace.admit(g, "document.open", false)?;
        if self.busy()
            || !self.scan.ptr_eq(&Arc::downgrade(&scan.flight))
            || scan.scope != self.scope
            || scan.epoch != self.epoch
            || scan.observations.iter().any(|(id, b, _)| {
                self.workspace.get(*id).is_err()
                    || self.workspace.get(*id).ok().and_then(|d| d.base()) != b.as_ref()
            })
        {
            return Err(self.rt.stale());
        }
        for (id, _, external) in scan.observations {
            if let Some(d) = self.workspace.docs.get_mut(&id) {
                d.external = external
            }
        }
        self.rescan = false;
        Ok(scan.entries)
    }
}
impl Drop for Host<'_, '_> {
    fn drop(&mut self) {
        let _ = self.rt.close(self.scope);
    }
}
