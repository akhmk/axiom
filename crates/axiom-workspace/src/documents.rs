use super::*;
pub use axiom_core::history::ViewId;
use axiom_core::{
    Byte, Version,
    command::{Access, Budget, Call, Registry, Request, Source},
    cursor::SelectionSet,
    history::{Input, Key, Limits, Outcome, Timeline, store::Schedule},
};
use std::{collections::BTreeMap, fs};
/// Logical identity, independent of paths and buffer lifetimes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DocumentId(pub u128);
/// Host-owned authority for a direct user action. Never deserialize it.
#[derive(Clone, Copy)]
pub struct Grant {
    /// Host authenticated source.
    pub source: Source,
    /// Effective command privileges.
    pub access: Access,
    /// Explicit approval to discard local text, replace an unrelated file or remove data.
    pub destructive: bool,
    /// Caller accepts replacement metadata limitations on ordinary local files.
    pub basic_metadata: bool,
}
impl Grant {
    pub(crate) fn check(self, write: bool) -> Result<()> {
        if matches!(self.source, Source::Agent | Source::Extension)
            || self.access.disabled
            || !self.access.read
            || !self.access.interact
            || write && (!self.access.write || self.access.read_only)
        {
            return Err(Error::Denied);
        }
        Ok(())
    }
}
/// Independent of whether in-memory edits exist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum External {
    /// Untitled or matches the last saved revision.
    Current,
    /// File absent.
    Missing,
    /// Same identity, changed bytes.
    Changed,
    /// Different physical identity.
    Replaced,
    /// Metadata changed.
    Metadata,
    /// Failed observation or ambiguous publication.
    Unknown,
}
/// Save routing. A copy never changes the backing or clean marker.
#[derive(Clone, Copy)]
pub enum Target<'a> {
    /// Write with the saved precondition.
    Current,
    /// Rebind to a fresh or explicitly approved destination.
    As(&'a Path, Option<&'a Revision>),
    /// Export an independent copy.
    Copy(&'a Path, Option<&'a Revision>),
}
/// Explicit auto-save trigger. Recovery checkpoints never imply auto-save.
#[derive(Clone, Copy, Default)]
pub enum AutoSave {
    /// No automatic writes.
    #[default]
    Off,
    /// Delay after the last document change.
    Idle(u64),
    /// Explicit host focus-loss or lifecycle signal.
    Lifecycle,
}
/// Live record. Only Workspace can mutate it.
pub struct Document<'r> {
    pub(crate) t: Timeline<'r>,
    pub(crate) key: Key,
    pub(crate) path: Option<PathBuf>,
    pub(crate) base: Option<Revision>,
    pub(crate) saved: Option<Snapshot>,
    pub(crate) format: Encoding,
    pub(crate) saved_format: Encoding,
    pub(crate) external: External,
    pub(crate) protected: Option<Version>,
    pub(crate) excluded: bool,
    pub(crate) observe_allowed: bool,
    pub(crate) pending: Option<(u128, PathBuf)>,
    pub(crate) edited: u64,
}
impl<'r> Document<'r> {
    /// Current immutable document and views.
    pub fn history(&self) -> &Timeline<'r> {
        &self.t
    }
    /// None for untitled.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }
    /// Saved byte and metadata precondition.
    pub fn base(&self) -> Option<&Revision> {
        self.base.as_ref()
    }
    /// Last acknowledged save snapshot, if retained.
    pub fn saved(&self) -> Option<&Snapshot> {
        self.saved.as_ref()
    }
    /// Current output format.
    pub fn encoding(&self) -> Encoding {
        self.format
    }
    /// Most recent observed divergence.
    pub fn external(&self) -> External {
        self.external
    }
    /// In-flight writer.
    pub fn saving(&self) -> bool {
        self.pending.is_some()
    }
    /// Most recently synchronized recovery version for this live incarnation.
    pub fn protected_version(&self) -> Option<Version> {
        self.protected
    }
    /// Exact comparison including format. Avoid polling on input dispatch.
    pub fn dirty(&self) -> bool {
        self.saved_format != self.format
            || self
                .saved
                .as_ref()
                .is_none_or(|s| !self.t.snapshot().same_text(s))
    }
    /// A due decision still requires ordinary authorization and save preconditions.
    pub fn due(&self, policy: AutoSave, ms: u64, event: bool) -> bool {
        let signal = match policy {
            AutoSave::Off => false,
            AutoSave::Idle(d) => ms.saturating_sub(self.edited) >= d,
            AutoSave::Lifecycle => event,
        };
        signal
            && self.path.is_some()
            && self.external == External::Current
            && !self.saving()
            && self.dirty()
    }
    fn authorize(&self, g: Grant, i: Input, id: &str) -> Result<()> {
        if i.source != g.source {
            return Err(Error::Denied);
        }
        self.t
            .view(i.view)?
            .prepare(
                self.t.snapshot(),
                g.source,
                Request {
                    base: i.base,
                    call: Call::new(id),
                },
            )
            .map_err(Fault::from)?;
        Ok(())
    }
}
/// Single writer. Only give this object to the trusted host.
pub struct Workspace<'r> {
    pub(crate) registry: &'r Registry,
    pub(crate) id: u128,
    pub(crate) roots: Roots,
    pub(crate) docs: BTreeMap<DocumentId, Document<'r>>,
    pub(crate) order: Vec<DocumentId>,
    pub(crate) active: Option<DocumentId>,
    pub(crate) schedule: Schedule,
    pub(crate) generation: u64,
    pub(crate) restricted: bool,
}
impl<'r> Workspace<'r> {
    /// Supply Registry::with_workspace and a stable host-selected storage domain.
    pub fn new(registry: &'r Registry, id: u128) -> Self {
        Self {
            registry,
            id,
            roots: Roots::empty(),
            docs: BTreeMap::new(),
            order: vec![],
            active: None,
            schedule: Schedule::default(),
            generation: 0,
            restricted: false,
        }
    }
    /// Host policy only. Restricted is sticky for this incarnation.
    pub fn trust(&mut self, value: Trust) {
        self.restricted |= value == Trust::Restricted;
        if !self.restricted || value == Trust::Restricted {
            self.roots.trust = value
        }
    }
    /// Approved ordered roots.
    pub fn roots(&self) -> &Roots {
        &self.roots
    }
    /// Install a fully validated manifest without carrying trust over.
    pub fn configure(&mut self, g: Grant, m: Manifest, approved: &[PathBuf]) -> Result<()> {
        self.admit(g, "workspace.add_root", true)?;
        self.roots = m.resolve(approved)?;
        Ok(())
    }
    /// Add an explicit local directory. Duplicate physical roots fail.
    pub fn add_root(&mut self, g: Grant, path: &Path, rules: Rules) -> Result<Root> {
        self.admit(g, "workspace.add_root", true)?;
        let k = Root(random()?);
        self.roots.add(k, path, rules)?;
        Ok(k)
    }
    /// Remove membership only. Open documents survive.
    pub fn remove_root(&mut self, g: Grant, k: Root) -> Result<()> {
        self.admit(g, "workspace.remove_root", true)?;
        let i = self
            .roots
            .items
            .iter()
            .position(|e| e.0 == k)
            .ok_or(Error::Missing)?;
        self.roots.items.remove(i);
        self.roots.trust = Trust::Unknown;
        Ok(())
    }
    pub(crate) fn admit(&self, g: Grant, id: &str, write: bool) -> Result<()> {
        if self.restricted {
            return Err(Error::Denied);
        }
        g.check(write)?;
        let def = self.registry.lookup(id).map_err(Fault::from)?;
        def.validate(1, axiom_core::command::Arg::None, 1)
            .map_err(Fault::from)?;
        Ok(())
    }
    /// Loaded documents in opening order.
    pub fn order(&self) -> &[DocumentId] {
        &self.order
    }
    /// Selected document.
    pub fn active(&self) -> Option<DocumentId> {
        self.active
    }
    /// Switch only to an existing document.
    pub fn activate(&mut self, id: DocumentId) -> Result<()> {
        self.get(id)?;
        self.active = Some(id);
        Ok(())
    }
    /// Lookup by logical identity.
    pub fn get(&self, id: DocumentId) -> Result<&Document<'r>> {
        self.docs.get(&id).ok_or(Error::Missing)
    }
    /// Find an existing backing or a physically identical alias.
    pub fn find(&self, path: &Path, identity: Option<FileId>) -> Option<DocumentId> {
        self.docs
            .iter()
            .find(|(_, d)| {
                d.path() == Some(path)
                    || identity.is_some_and(|i| d.base().is_some_and(|b| b.id == i))
            })
            .map(|(id, _)| *id)
    }
    fn get_mut(&mut self, id: DocumentId) -> Result<&mut Document<'r>> {
        self.docs.get_mut(&id).ok_or(Error::Missing)
    }
    pub(crate) fn insert(
        &mut self,
        g: Grant,
        b: TextBuffer,
        path: Option<PathBuf>,
        base: Option<Revision>,
        format: Encoding,
    ) -> Result<DocumentId> {
        if self.docs.len() >= 1024 {
            return Err(Error::Limit);
        }
        let id = DocumentId(random()?);
        if self.docs.contains_key(&id) {
            return Err(Error::Conflict);
        }
        let key = Key {
            workspace: self.id,
            document: id.0,
            history: random()?,
        };
        let mut t = Timeline::new(self.registry, key, b, Limits::default())?;
        t.attach(
            ViewId(1),
            SelectionSet::new(t.snapshot(), Byte(0))?,
            g.access,
        )?;
        let saved = base.as_ref().map(|_| t.snapshot().clone());
        self.docs.insert(
            id,
            Document {
                t,
                key,
                path,
                base,
                saved,
                format,
                saved_format: format,
                external: External::Current,
                protected: None,
                excluded: false,
                observe_allowed: true,
                pending: None,
                edited: 0,
            },
        );
        self.order.push(id);
        self.active = Some(id);
        Ok(id)
    }
    /// Untitled drafts remain unsaved even before the first edit.
    pub fn new_document(&mut self, g: Grant, ms: u64) -> Result<DocumentId> {
        self.admit(g, "document.new", true)?;
        let id = self.insert(g, TextBuffer::new()?, None, None, Encoding::Utf8)?;
        self.schedule.changed(ms, 0);
        Ok(id)
    }
    /// Synchronous checked open. Duplicate opens share the existing writer.
    pub fn open(&mut self, g: Grant, path: &Path, format: Option<Encoding>) -> Result<DocumentId> {
        self.admit(g, "document.open", false)?;
        let fid = disk::regular(&disk::open(path)?)?;
        if self
            .docs
            .values()
            .any(|d| d.pending.as_ref().is_some_and(|(_, p)| p == path))
        {
            return Err(Error::Busy);
        }
        if let Some(id) = self.find(path, Some(fid)) {
            if self.get(id)?.base().is_none_or(|r| r.id != fid) {
                return Err(Error::Conflict);
            }
            self.active = Some(id);
            return Ok(id);
        }
        let (b, e, r) = disk::load(path, format)?;
        if fid != r.id {
            return Err(Error::Conflict);
        }
        self.insert(g, b, Some(path.to_owned()), Some(r), e)
    }
    /// Host opens an independent pane on the same writer.
    pub fn attach(&mut self, id: DocumentId, v: ViewId, set: SelectionSet, g: Grant) -> Result<()> {
        self.admit(g, "document.open", false)?;
        self.get_mut(id)?.t.attach(v, set, g.access)?;
        Ok(())
    }
    /// Closing the last pane requires an explicit document close.
    pub fn detach(&mut self, id: DocumentId, v: ViewId) -> Result<()> {
        let d = self.get_mut(id)?;
        if d.t.panes().count() <= 1 {
            return Err(Error::Conflict);
        }
        d.t.close(v)?;
        d.pending = None;
        Ok(())
    }
    /// Close including all views. Dirty documents require explicit discard authority.
    pub fn close(&mut self, g: Grant, id: DocumentId, i: Input) -> Result<()> {
        self.admit(g, "document.close", false)?;
        let d = self.get(id)?;
        d.authorize(g, i, "document.close")?;
        if d.saving() {
            return Err(Error::Busy);
        }
        if d.dirty() {
            g.check(true)?;
            if !g.destructive {
                return Err(Error::Denied);
            }
        }
        self.docs.remove(&id);
        self.schedule.changed(i.millis, 0);
        self.order.retain(|x| *x != id);
        if self.active == Some(id) {
            self.active = self.order.last().copied()
        }
        Ok(())
    }
    /// Run an editor command including undo and redo through the single history owner.
    pub fn execute(
        &mut self,
        id: DocumentId,
        i: Input,
        call: Call<'_>,
        budget: &Budget,
    ) -> Result<Outcome> {
        if self.restricted {
            return Err(Error::Denied);
        }
        let d = self.get_mut(id)?;
        let out = d.t.execute(i, call, budget)?;
        if !out.changes.is_empty() {
            d.edited = i.millis;
            let bytes = out
                .changes
                .iter()
                .flat_map(|set| set.changes())
                .map(|c| (c.old.end.0 - c.old.start.0 + c.new.end.0 - c.new.start.0) as u64)
                .sum();
            self.schedule.changed(i.millis, bytes)
        }
        Ok(out)
    }
    /// Explicit metadata conversion. The actual write stays separate.
    pub fn convert(&mut self, g: Grant, id: DocumentId, i: Input, format: Encoding) -> Result<()> {
        self.admit(g, "document.save", true)?;
        let d = self.get_mut(id)?;
        d.authorize(g, i, "document.save")?;
        if d.format != format {
            d.format = format;
            d.edited = i.millis;
            d.protected = None;
            self.schedule.changed(i.millis, 0)
        }
        Ok(())
    }
    /// Reconcile after focus or watcher hints. Never modify text.
    pub fn observe(&mut self, id: DocumentId) -> Result<External> {
        if self.restricted {
            return Err(Error::Denied);
        }
        let d = self.get_mut(id)?;
        if !d.observe_allowed {
            return Err(Error::Denied);
        }
        let Some(p) = d.path() else {
            return Ok(External::Current);
        };
        d.external = match compare_revision(&d.base, revision(p)) {
            Ok(value) => value,
            Err(e) => {
                d.external = External::Unknown;
                return Err(e);
            }
        };
        Ok(d.external)
    }
    /// Read a competing version for comparison without replacing the local draft.
    pub fn compare(
        &self,
        g: Grant,
        id: DocumentId,
        format: Option<Encoding>,
    ) -> Result<(Snapshot, Encoding, Revision)> {
        self.admit(g, "document.open", false)?;
        let path = self.get(id)?.path().ok_or(Error::Path)?;
        let (b, e, rev) = disk::load(path, format)?;
        Ok((b.snapshot(), e, rev))
    }
    /// Explicit replacement starts fresh history. Retain valid endpoints, reset invalid panes.
    pub fn reload(
        &mut self,
        g: Grant,
        id: DocumentId,
        i: Input,
        encoding: Option<Encoding>,
    ) -> Result<()> {
        self.admit(g, "document.reload", true)?;
        let d = self.get(id)?;
        d.authorize(g, i, "document.reload")?;
        if d.saving() {
            return Err(Error::Busy);
        }
        if d.dirty() && !g.destructive {
            return Err(Error::Conflict);
        }
        let path = d.path().ok_or(Error::Path)?;
        let (b, e, r) = disk::load(path, encoding)?;
        if self
            .docs
            .iter()
            .any(|(k, x)| *k != id && x.base().is_some_and(|base| base.id == r.id))
        {
            return Err(Error::Alias);
        }
        let key = Key {
            history: random()?,
            ..d.key
        };
        let mut t = Timeline::new(self.registry, key, b, Limits::default())?;
        for v in d.t.panes() {
            let packed = axiom_core::history::store::pack_view(d.t.view(v)?.view())?;
            let set = match axiom_core::history::store::unpack_view(t.snapshot(), &packed) {
                Ok(set) => set,
                Err(_) => SelectionSet::new(t.snapshot(), Byte(0))?,
            };
            t.attach(
                v,
                set,
                if v == i.view {
                    g.access
                } else {
                    Access::default()
                },
            )?
        }
        let d = self.get_mut(id)?;
        d.saved = Some(t.snapshot().clone());
        d.t = t;
        d.key = key;
        d.base = Some(r);
        d.format = e;
        d.saved_format = e;
        d.observe_allowed = true;
        d.external = External::Current;
        d.protected = None;
        self.schedule.changed(i.millis, 0);
        Ok(())
    }
    /// Refresh a pane's grant including panes disabled after reload.
    pub fn policy(&mut self, id: DocumentId, v: ViewId, a: Access) -> Result<()> {
        let d = self.get_mut(id)?;
        d.t.policy(v, a)?;
        d.pending = None;
        Ok(())
    }
    /// Reserve the sole save lane. The returned plan can prepare on a worker.
    pub fn plan(&mut self, g: Grant, id: DocumentId, i: Input, target: Target<'_>) -> Result<Save> {
        self.reserve(g, id, i, target, true)
    }
    pub(crate) fn reserve(
        &mut self,
        g: Grant,
        id: DocumentId,
        i: Input,
        target: Target<'_>,
        check_disk: bool,
    ) -> Result<Save> {
        let d = self.get(id)?;
        if d.saving() {
            return Err(Error::Busy);
        }
        let (name, p, expected, copy) = match target {
            Target::Current => {
                if d.external != External::Current {
                    return Err(Error::Conflict);
                }
                (
                    "document.save",
                    d.path().ok_or(Error::Path)?,
                    d.base(),
                    false,
                )
            }
            Target::As(p, r) => ("document.save_as", p, r, false),
            Target::Copy(p, r) => ("document.copy", p, r, true),
        };
        self.admit(g, name, true)?;
        d.authorize(g, i, name)?;
        if expected.is_some() && (!g.basic_metadata || name != "document.save" && !g.destructive) {
            return Err(Error::Denied);
        }
        if name != "document.save" && self.find(p, expected.map(|r| r.id)).is_some() {
            return Err(Error::Alias);
        }
        if self
            .docs
            .values()
            .any(|x| x.pending.as_ref().is_some_and(|(_, path)| path == p))
        {
            return Err(Error::Busy);
        }
        let parent = disk::parent(p)?.1;
        if check_disk {
            disk::candidate(p, expected)?;
        }
        let job = Save {
            token: random()?,
            id,
            path: p.to_owned(),
            parent,
            snapshot: d.t.snapshot().clone(),
            format: d.format,
            expected: expected.cloned(),
            copy,
            name,
            view: i.view,
            source: i.source,
        };
        let d = self.get_mut(id)?;
        if check_disk {
            d.t.boundary();
        }
        d.pending = Some((job.token, job.path.clone()));
        Ok(job)
    }
    /// Explicitly cancel unpublished work. Late completions cannot acquire the lane.
    pub fn cancel(&mut self, id: DocumentId) -> Result<()> {
        self.get_mut(id)?.pending = None;
        Ok(())
    }
    /// Publish only the matching reservation. Acknowledge the captured snapshot alone.
    pub fn finish(&mut self, g: Grant, prepared: Prepared, ms: u64) -> Result<Revision> {
        let Prepared(job, result) = prepared;
        let d = self.get(job.id)?;
        if d.pending.as_ref().map(|x| x.0) != Some(job.token) {
            return Err(Error::Conflict);
        }
        self.cancel(job.id)?;
        self.admit(g, job.name, true)?;
        if job.source != g.source
            || job.expected.is_some()
                && (!g.basic_metadata || job.name != "document.save" && !g.destructive)
        {
            return Err(Error::Denied);
        }
        let d = self.get(job.id)?;
        d.t.view(job.view)?
            .availability(
                g.source,
                self.registry.lookup(job.name).map_err(Fault::from)?,
            )
            .map_err(Fault::from)?;
        if job.name != "document.save"
            && self
                .find(&job.path, job.expected.as_ref().map(|r| r.id))
                .is_some()
        {
            return Err(Error::Alias);
        }
        let r = match result?.publish(job.expected.as_ref()) {
            Ok(r) => r,
            Err(e) => {
                if !job.copy && job.name == "document.save" {
                    self.get_mut(job.id)?.external = External::Unknown
                }
                return Err(e);
            }
        };
        if !job.copy {
            let d = self.get_mut(job.id)?;
            d.path = Some(job.path);
            d.base = Some(r.clone());
            d.saved = Some(job.snapshot);
            d.saved_format = job.format;
            d.observe_allowed = true;
            d.external = External::Current;
            d.protected = None;
            self.schedule.changed(ms, 0)
        }
        Ok(r)
    }
    /// Convenience synchronous save. For typed-ahead edits use plan and finish.
    pub fn save(
        &mut self,
        g: Grant,
        id: DocumentId,
        i: Input,
        target: Target<'_>,
    ) -> Result<Revision> {
        let job = self.plan(g, id, i, target)?;
        self.finish(g, job.prepare(), i.millis)
    }
}
pub(crate) fn compare_revision(
    base: &Option<Revision>,
    current: Result<Revision>,
) -> Result<External> {
    Ok(match current {
        Ok(r) => match base {
            None => External::Unknown,
            Some(old) if *old == r => External::Current,
            Some(old) if old.id != r.id => External::Replaced,
            Some(old) if old.digest == r.digest => External::Metadata,
            _ => External::Changed,
        },
        Err(Error::Io(io::ErrorKind::NotFound, _)) => External::Missing,
        Err(e) => return Err(e),
    })
}
/// Single-use captured write, independent of the editor borrow.
pub struct Save {
    pub(crate) token: u128,
    id: DocumentId,
    path: PathBuf,
    parent: FileId,
    pub(crate) snapshot: Snapshot,
    pub(crate) format: Encoding,
    expected: Option<Revision>,
    copy: bool,
    name: &'static str,
    view: ViewId,
    source: Source,
}
/// Includes preparation failures so finish can release the reservation.
pub struct Prepared(Save, Result<disk::Stage>);
impl Save {
    pub(crate) fn verify(&self) -> Result<()> {
        disk::candidate(&self.path, self.expected.as_ref())
    }
    pub(crate) fn commit(self) -> Result<Revision> {
        let Prepared(job, result) = self.prepare();
        result?.publish(job.expected.as_ref())
    }
    /// Create and synchronize an exclusive sibling. Pass the result to finish even on failure.
    pub fn prepare(self) -> Prepared {
        let stage = disk::Stage::write(&self.path, self.parent, self.token, |w| {
            encode(&self.snapshot, self.format, w)
        });
        Prepared(self, stage)
    }
}
/// Trusted, root-relative filesystem action on closed paths.
pub enum Action<'a> {
    /// One new directory.
    Directory,
    /// Copy an ordinary file to a missing sibling or descendant of the root.
    Copy(&'a Path),
    /// Same-volume rename, destination must be missing.
    Move(&'a Path),
    /// Explicit permanent removal, empty directories only.
    Delete,
}
impl Workspace<'_> {
    /// No recursive effects, shell, implicit overwrite or fallback from trash.
    pub fn act(&self, g: Grant, k: Root, rel: &Path, action: Action<'_>) -> Result<()> {
        let name = match action {
            Action::Directory => "filesystem.create_directory",
            Action::Copy(_) => "filesystem.copy",
            Action::Move(_) => "filesystem.move",
            Action::Delete => "filesystem.delete",
        };
        self.admit(g, name, true)?;
        if self.roots.trust() != Trust::Trusted {
            return Err(Error::Denied);
        }
        let path = self.roots.resolve(k, rel)?;
        if matches!(action, Action::Directory) {
            fs::create_dir(path)?;
            return Ok(());
        }
        let m = fs::symlink_metadata(&path)?;
        if disk::link(&m) || !m.is_dir() && !m.is_file() {
            return Err(Error::Kind);
        }
        let canonical = fs::canonicalize(&path)?;
        let fid = if m.is_file() {
            let f = disk::open(&path)?;
            disk::single(&f)?;
            Some(disk::regular(&f)?)
        } else {
            None
        };
        if self.find(&path, fid).is_some()
            || self.docs.values().any(|d| !d.observe_allowed)
            || self.roots.iter().any(|(_, p)| p.starts_with(&canonical))
            || self.docs.values().any(|d| {
                d.saving()
                    || d.path().is_some_and(|p| {
                        fs::canonicalize(p).map_or(true, |n| n.starts_with(&canonical))
                    })
            })
        {
            return Err(Error::Busy);
        }
        match action {
            Action::Delete => {
                if !g.destructive {
                    return Err(Error::Denied);
                }
                if m.is_dir() {
                    fs::remove_dir(path)?
                } else {
                    fs::remove_file(path)?
                }
            }
            Action::Copy(to) | Action::Move(to) => {
                let dest = self.roots.resolve(k, to)?;
                if self.find(&dest, None).is_some() {
                    return Err(Error::Busy);
                }
                if dest.try_exists()? {
                    return Err(Error::Exists);
                }
                if matches!(action, Action::Copy(_)) {
                    if !m.is_file() {
                        return Err(Error::Kind);
                    }
                    let r = revision(&path)?;
                    let stage =
                        disk::Stage::write(&dest, disk::parent(&dest)?.1, random()?, |w| {
                            use io::Read;
                            io::copy(&mut disk::open(&path)?.take(r.size + 1), w)?;
                            Ok(())
                        })?;
                    if revision(&path)? != r || !stage.matches(&r) {
                        return Err(Error::Conflict);
                    }
                    stage.publish(None)?;
                } else {
                    if !g.destructive {
                        return Err(Error::Denied);
                    }
                    if m.is_dir() {
                        if dest.try_exists()? {
                            return Err(Error::Exists);
                        }
                        fs::rename(path, dest)?;
                    } else {
                        fs::hard_link(&path, dest)?;
                        fs::remove_file(path).map_err(|_| Error::Uncertain)?;
                    }
                }
            }
            Action::Directory => return Err(Error::Kind),
        }
        Ok(())
    }
}
