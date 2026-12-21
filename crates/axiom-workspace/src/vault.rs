use super::*;
use axiom_core::{
    Byte, MAX_BYTES,
    command::{Access, Registry},
    cursor::SelectionSet,
    history::{
        Key, Limits, Timeline,
        store::{self, Thresholds},
    },
};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce, aead::AeadInPlace};
use std::{
    fs::File,
    io::{Read, Seek, Write},
    time::{Duration, UNIX_EPOCH},
};
use zeroize::Zeroizing;

const MAGIC: &[u8; 8] = b"AXDRAF01";
const MAX: usize = 256 << 20;
/// Host policy intersection. Require verified user-private local storage outside projects and sync roots.
#[derive(Clone, Copy, Default)]
pub struct Privacy {
    /// Global and workspace opt-in, rechecked on every request.
    pub enabled: bool,
    /// Host verified location and private ACL.
    pub private: bool,
    /// Include deleted source and undo graph. Separate from draft recovery.
    pub history: bool,
    /// Maximum bytes across two generations, up to 512 MiB.
    pub bytes: usize,
}
impl Privacy {
    pub(crate) fn cap(self) -> Result<usize> {
        if !self.enabled || !self.private {
            return Err(Error::Denied);
        }
        if !(1024..=2 * MAX).contains(&self.bytes) {
            return Err(Error::Limit);
        }
        Ok(self.bytes / 2)
    }
    fn policy(self) -> store::Policy {
        store::Policy {
            enabled: self.enabled && self.history,
            workspace: true,
            document: true,
            protected: self.private,
            bytes: self.bytes,
        }
    }
}
struct Body(Vec<u8>, usize);
impl Body {
    fn put(&mut self, b: &[u8]) -> Result<()> {
        if self.0.len().saturating_add(b.len()) > self.1 {
            return Err(Error::Limit);
        }
        self.0.extend_from_slice(b);
        Ok(())
    }
    fn num(&mut self, v: u64) -> Result<()> {
        self.put(&v.to_le_bytes())
    }
    fn id(&mut self, v: u128) -> Result<()> {
        self.put(&v.to_le_bytes())
    }
    fn blob(&mut self, b: &[u8]) -> Result<()> {
        self.num(b.len() as u64)?;
        self.put(b)
    }
    fn path(&mut self, p: &Path) -> Result<()> {
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStrExt;
            self.blob(
                &p.as_os_str()
                    .encode_wide()
                    .flat_map(u16::to_le_bytes)
                    .collect::<Vec<_>>(),
            )
        }
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            self.blob(p.as_os_str().as_bytes())
        }
    }
    fn revision(&mut self, r: &Revision) -> Result<()> {
        let d = r
            .modified
            .duration_since(UNIX_EPOCH)
            .map_err(|_| Error::Metadata)?;
        self.num(r.id.0)?;
        self.num(r.id.1)?;
        self.put(&r.digest)?;
        self.num(r.size)?;
        self.num(d.as_secs())?;
        self.num(d.subsec_nanos().into())?;
        self.num(r.links)?;
        self.num(r.mode.into())?;
        self.put(&[r.readonly as u8])
    }
}
struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n).ok_or(Error::Corrupt)?;
        self.0 = b;
        Ok(a)
    }
    fn fixed<const N: usize>(&mut self) -> Result<[u8; N]> {
        self.take(N)?.try_into().map_err(|_| Error::Corrupt)
    }
    fn byte(&mut self) -> Result<u8> {
        Ok(self.fixed::<1>()?[0])
    }
    fn flag(&mut self) -> Result<bool> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Error::Corrupt),
        }
    }
    fn num(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.fixed()?))
    }
    fn id(&mut self) -> Result<u128> {
        Ok(u128::from_le_bytes(self.fixed()?))
    }
    fn count(&mut self, max: usize) -> Result<usize> {
        let n = self.num()?;
        if n > max as u64 {
            return Err(Error::Limit);
        }
        Ok(n as usize)
    }
    fn blob(&mut self, max: usize) -> Result<&'a [u8]> {
        let n = self.count(max)?;
        self.take(n)
    }
    fn path(&mut self) -> Result<PathBuf> {
        let b = self.blob(131072)?;
        #[cfg(windows)]
        let p = {
            use std::os::windows::ffi::OsStringExt;
            if b.len() % 2 != 0 {
                return Err(Error::Corrupt);
            }
            PathBuf::from(std::ffi::OsString::from_wide(
                &b.chunks_exact(2)
                    .map(|x| u16::from_le_bytes([x[0], x[1]]))
                    .collect::<Vec<_>>(),
            ))
        };
        #[cfg(unix)]
        let p = {
            use std::os::unix::ffi::OsStrExt;
            PathBuf::from(std::ffi::OsStr::from_bytes(b))
        };
        disk::legal(&p)?;
        if !p.is_absolute() {
            return Err(Error::Path);
        }
        Ok(p)
    }
    fn revision(&mut self) -> Result<Revision> {
        let id = FileId(self.num()?, self.num()?);
        let digest = self.fixed()?;
        let size = self.num()?;
        let modified = UNIX_EPOCH
            .checked_add(Duration::new(self.num()?, self.count(999999999)? as u32))
            .ok_or(Error::Corrupt)?;
        Ok(Revision {
            id,
            digest,
            size,
            modified,
            links: self.num()?,
            mode: self.count(u32::MAX as usize)? as u32,
            readonly: self.flag()?,
        })
    }
}
/// Minimal authenticated preview. Inspect without opening any original paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Preview {
    /// Confirmed generation.
    pub generation: u64,
    /// Host-supplied Unix seconds.
    pub timestamp: u64,
    /// Number of included documents.
    pub documents: usize,
    /// At least one unsaved draft.
    pub dirty: bool,
    /// Explicit clean shutdown marker. Does not imply clean documents.
    pub shutdown: bool,
}
fn header(r: &mut Reader<'_>, id: u128) -> Result<Preview> {
    if r.take(8)? != MAGIC || r.id()? != id || r.flag()? != cfg!(windows) {
        return Err(Error::Corrupt);
    }
    let generation = r.num()?;
    if generation == 0 {
        return Err(Error::Corrupt);
    }
    Ok(Preview {
        generation,
        timestamp: r.num()?,
        documents: r.count(1024)?,
        dirty: r.flag()?,
        shutdown: r.flag()?,
    })
}
struct Draft {
    key: Key,
    format: Encoding,
    saved_format: Encoding,
    path: Option<PathBuf>,
    base: Option<Revision>,
    pending: Option<(u128, PathBuf)>,
    text: Snapshot,
    saved: Option<Snapshot>,
    views: Vec<(ViewId, SelectionSet)>,
    history: Option<store::Frozen>,
}
impl Draft {
    fn dirty(&self) -> bool {
        self.format != self.saved_format
            || self.saved.as_ref().is_none_or(|s| !self.text.same_text(s))
    }
}
pub(crate) struct Capture {
    id: u128,
    generation: u64,
    roots: Roots,
    active: Option<DocumentId>,
    docs: Vec<Draft>,
    privacy: Privacy,
}
impl Capture {
    pub(crate) fn new(w: &Workspace<'_>, p: Privacy) -> Result<Self> {
        p.cap()?;
        if w.restricted {
            return Err(Error::Denied);
        }
        let mut docs = Vec::new();
        for d in w.order.iter().map(|k| &w.docs[k]).filter(|d| !d.excluded) {
            let mut views = Vec::new();
            for v in d.t.panes() {
                views.push((v, d.t.view(v)?.view().clone()))
            }
            let history = if p.history && d.t.groups() > 0 {
                Some(store::Frozen::capture(&d.t, p.policy())?)
            } else {
                None
            };
            docs.push(Draft {
                key: d.key,
                format: d.format,
                saved_format: d.saved_format,
                path: d.path.clone(),
                base: d.base.clone(),
                pending: d.pending.clone(),
                text: d.t.snapshot().clone(),
                saved: d.saved.clone(),
                views,
                history,
            });
        }
        Ok(Self {
            id: w.id,
            generation: w.generation,
            roots: w.roots.clone(),
            active: w.active.filter(|id| !w.docs[id].excluded),
            docs,
            privacy: p,
        })
    }
}
fn serialize(w: &Capture, ts: u64, shutdown: bool) -> Result<Vec<u8>> {
    let p = w.privacy;
    let mut b = Body(vec![], p.cap()? - 40);
    b.put(MAGIC)?;
    b.id(w.id)?;
    b.put(&[cfg!(windows) as u8])?;
    b.num(w.generation.checked_add(1).ok_or(Error::Limit)?)?;
    b.num(ts)?;
    let docs = &w.docs;
    b.num(docs.len() as u64)?;
    let active = w.active;
    b.put(&[docs.iter().any(|d| d.dirty()) as u8, shutdown as u8])?;
    b.id(active.map_or(0, |x| x.0))?;
    b.num(w.roots.items.len() as u64)?;
    for (k, path, fid, rules) in &w.roots.items {
        b.id(k.0)?;
        b.path(path)?;
        b.num(fid.0)?;
        b.num(fid.1)?;
        let mut s = String::new();
        for (pat, hide) in &rules.0 {
            if !hide {
                s.push('!')
            }
            s.push_str(pat);
            s.push('\n')
        }
        b.blob(s.as_bytes())?
    }
    for d in docs {
        b.id(d.key.document)?;
        b.id(d.key.history)?;
        b.num(d.text.version().revision())?;
        b.put(&[d.format as u8, d.saved_format as u8, d.path.is_some() as u8])?;
        if let Some(path) = &d.path {
            b.path(path)?;
            b.revision(d.base.as_ref().ok_or(Error::Conflict)?)?
        }
        b.put(&[d.pending.is_some() as u8])?;
        if let Some((token, path)) = &d.pending {
            b.id(*token)?;
            b.path(path)?
        }
        b.num(d.text.len_bytes() as u64)?;
        for piece in d.text.chunks() {
            b.put(piece.as_bytes())?
        }
        b.num(d.views.len() as u64)?;
        for (v, set) in &d.views {
            b.num(v.0)?;
            b.blob(&store::pack_view(set)?)?
        }
        if let Some(history) = &d.history {
            b.blob(&history.encode(p.policy())?)?
        } else {
            b.num(0)?
        }
    }
    Ok(b.0)
}
/// Partial restore diagnostics. No path names or source content.
#[derive(Debug, PartialEq, Eq)]
pub enum Issue {
    /// Missing, changed or unapproved root.
    Root(Root),
    /// Unverified or divergent backing. The recovered text remains intact.
    Backing(DocumentId, External),
    /// Invalid selection reset to a caret.
    Selection(DocumentId),
    /// Incompatible or disabled graph. Draft survives.
    History(DocumentId),
    /// An interrupted attempt has a staged sibling.
    Staged(DocumentId),
    /// Destination contains the recovered output. No automatic acknowledgement.
    MatchesDraft(DocumentId),
    /// No conclusive evidence of save completion.
    Interrupted(DocumentId),
}
fn restore<'r>(
    data: &[u8],
    registry: &'r Registry,
    id: u128,
    p: Privacy,
    mut approved: impl FnMut(&Path) -> bool,
) -> Result<(Workspace<'r>, Vec<Issue>)> {
    let mut r = Reader(data);
    let preview = header(&mut r, id)?;
    registry
        .lookup("document.recover")
        .map_err(|_| Error::Denied)?;
    let mut w = Workspace::new(registry, id);
    w.generation = preview.generation;
    let active = DocumentId(r.id()?);
    let mut issues = vec![];
    for _ in 0..r.count(64)? {
        let k = Root(r.id()?);
        let path = r.path()?;
        let fid = FileId(r.num()?, r.num()?);
        let rules = Rules::parse(std::str::from_utf8(r.blob(16640)?).map_err(|_| Error::Corrupt)?)?;
        if !approved(&path) || disk::dir(&path) != Ok(fid) || w.roots.add(k, &path, rules).is_err()
        {
            issues.push(Issue::Root(k))
        }
    }
    for _ in 0..preview.documents {
        let key = Key {
            workspace: id,
            document: r.id()?,
            history: r.id()?,
        };
        let doc = DocumentId(key.document);
        if w.docs.contains_key(&doc) {
            return Err(Error::Corrupt);
        }
        let _prior_revision = r.num()?;
        let format = Encoding::parse(r.byte()?)?;
        let saved_format = Encoding::parse(r.byte()?)?;
        let (path, base) = if r.flag()? {
            let path = r.path()?;
            let rev = r.revision()?;
            if w.find(&path, Some(rev.id)).is_some() {
                return Err(Error::Corrupt);
            }
            (Some(path), Some(rev))
        } else {
            (None, None)
        };
        let attempt = if r.flag()? {
            Some((r.id()?, r.path()?))
        } else {
            None
        };
        let text = TextBuffer::from_bytes(r.blob(MAX_BYTES)?)?;
        if let Some((token, dest)) = attempt {
            let sibling = disk::sibling(&dest, token);
            let issue = if approved(&sibling) && revision(&sibling).is_ok() {
                Issue::Staged(doc)
            } else if approved(&dest)
                && disk::load(&dest, Some(format))
                    .is_ok_and(|(b, _, _)| b.view().same_text(text.view()))
            {
                Issue::MatchesDraft(doc)
            } else {
                Issue::Interrupted(doc)
            };
            issues.push(issue)
        }
        let mut t = Timeline::new(registry, key, text, Limits::default())?;
        let n = r.count(64)?;
        if n == 0 {
            return Err(Error::Corrupt);
        }
        for _ in 0..n {
            let v = ViewId(r.num()?);
            let set = match store::unpack_view(t.snapshot(), r.blob(4 << 20)?) {
                Ok(s) => s,
                Err(_) => {
                    issues.push(Issue::Selection(doc));
                    SelectionSet::new(t.snapshot(), Byte(0))?
                }
            };
            t.attach(v, set, Access::default())?;
        }
        let image = r.blob(MAX)?;
        if !image.is_empty() && store::restore(&mut t, p.policy(), image).is_err() {
            issues.push(Issue::History(doc))
        }
        let mut saved = None;
        let mut external = External::Current;
        let observe_allowed = path.as_deref().is_none_or(&mut approved);
        if let (Some(path), Some(original)) = (&path, &base) {
            external = if !observe_allowed {
                External::Unknown
            } else {
                match disk::load(path, Some(saved_format)) {
                    Ok((b, _, ref rev)) if rev == original => {
                        saved = Some(b.snapshot());
                        External::Current
                    }
                    Ok((_, _, ref rev)) if rev.id != original.id => External::Replaced,
                    Ok(_) => External::Changed,
                    Err(Error::Io(io::ErrorKind::NotFound, _)) => External::Missing,
                    Err(_) => External::Unknown,
                }
            };
            if external != External::Current {
                issues.push(Issue::Backing(doc, external))
            }
        }
        let protected = Some(t.snapshot().version());
        w.docs.insert(
            doc,
            Document {
                t,
                key,
                path,
                base,
                saved,
                format,
                saved_format,
                external,
                protected,
                excluded: false,
                observe_allowed,
                pending: None,
                edited: 0,
            },
        );
        w.order.push(doc);
    }
    if !r.0.is_empty() || active.0 != 0 && !w.docs.contains_key(&active) {
        return Err(Error::Corrupt);
    }
    w.active = if active.0 == 0 {
        w.order.last().copied()
    } else {
        Some(active)
    };
    Ok((w, issues))
}
/// Exclusive encrypted pair for one workspace. Key material comes from a trusted host vault.
pub struct Vault {
    id: u128,
    key: Zeroizing<[u8; 32]>,
    slots: [File; 2],
    active: usize,
    preview: Option<Preview>,
    blocked: bool,
    base: PathBuf,
    identity: FileId,
}
fn decrypt(f: &mut File, id: u128, key: &[u8; 32], max: usize) -> Result<Zeroizing<Vec<u8>>> {
    if f.metadata()?.len() > max as u64 {
        return Err(Error::Limit);
    }
    f.rewind()?;
    let mut nonce = [0; 24];
    f.read_exact(&mut nonce).map_err(|e| {
        if e.kind() == io::ErrorKind::UnexpectedEof {
            Error::Corrupt
        } else {
            e.into()
        }
    })?;
    let mut b = Zeroizing::new(Vec::new());
    f.take(max as u64).read_to_end(&mut b)?;
    XChaCha20Poly1305::new(key.into())
        .decrypt_in_place(XNonce::from_slice(&nonce), &id.to_le_bytes(), &mut *b)
        .map_err(|_| Error::Corrupt)?;
    Ok(b)
}
impl Vault {
    /// Open in an approved, private, existing directory. Both slots remain locked.
    pub fn open(base: &Path, id: u128, key: [u8; 32], p: Privacy) -> Result<Self> {
        let cap = p.cap()?;
        let identity = disk::dir(base)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if base.metadata()?.permissions().mode() & 0o077 != 0 {
                return Err(Error::Denied);
            }
        }
        let slot = |i: u8| -> Result<File> {
            let path = base.join(format!("{id:032x}-{i}.axd"));
            if path.try_exists()? {
                disk::check(&path)?;
                if !path.is_file() {
                    return Err(Error::Kind);
                }
            }
            let f = disk::options().create(true).write(true).open(path)?;
            disk::single(&f)?;
            disk::exclusive(&f)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if f.metadata()?.permissions().mode() & 0o077 != 0 {
                    return Err(Error::Denied);
                }
            }
            Ok(f)
        };
        let mut v = Self {
            id,
            key: Zeroizing::new(key),
            slots: [slot(0)?, slot(1)?],
            active: 1,
            preview: None,
            blocked: false,
            base: base.to_owned(),
            identity,
        };
        disk::sync_dir(base)?;
        for (i, f) in v.slots.iter_mut().enumerate() {
            if f.metadata()?.len() == 0 {
                continue;
            }
            let data = match decrypt(f, id, &v.key, cap) {
                Ok(x) => x,
                Err(Error::Corrupt) => {
                    v.blocked = true;
                    continue;
                }
                Err(e) => return Err(e),
            };
            let info = header(&mut Reader(&data), id)?;
            if v.preview.is_some_and(|x| x.generation == info.generation) {
                return Err(Error::Conflict);
            }
            if v.preview.is_none_or(|x| x.generation < info.generation) {
                v.preview = Some(info);
                v.active = i
            }
        }
        if v.blocked && v.preview.is_none() {
            return Err(Error::Corrupt);
        }
        Ok(v)
    }
    /// No source or paths exposed.
    pub fn preview(&self) -> Option<Preview> {
        self.preview
    }
    /// Preserve both files for review on damage or uncertain sync.
    pub fn blocked(&self) -> bool {
        self.blocked
    }
    /// Total logical bytes in the two slots.
    pub fn bytes(&self) -> Result<u64> {
        Ok(self.slots[0].metadata()?.len() + self.slots[1].metadata()?.len())
    }
    fn verify_slots(&self) -> Result<()> {
        if disk::dir(&self.base)? != self.identity {
            return Err(Error::Conflict);
        }
        for (i, f) in self.slots.iter().enumerate() {
            disk::single(f)?;
            let p = self.base.join(format!("{:032x}-{i}.axd", self.id));
            if disk::regular(&disk::open(&p)?)? != disk::regular(f)? {
                return Err(Error::Conflict);
            }
        }
        Ok(())
    }
    /// Explicit user recovery. No grants, modifications to originals or project execution.
    pub fn recover<'r>(
        &mut self,
        r: &'r Registry,
        p: Privacy,
        approved: impl FnMut(&Path) -> bool,
    ) -> Result<(Workspace<'r>, Vec<Issue>)> {
        let cap = p.cap()?;
        if self.preview.is_none() {
            return Err(Error::Missing);
        }
        let b = decrypt(&mut self.slots[self.active], self.id, &self.key, cap)?;
        restore(&b, r, self.id, p, approved)
    }
    /// Permanently clear logical slots only after confirmation. Unsaved drafts require explicit discard.
    pub fn clear(self, p: Privacy, discard: bool) -> Result<()> {
        p.cap()?;
        if self.blocked || !discard {
            return Err(Error::Denied);
        }
        self.verify_slots()?;
        for i in [1 - self.active, self.active] {
            self.slots[i].set_len(0)?;
            self.slots[i].sync_all()?
        }
        Ok(())
    }
    /// Retire only clean, acknowledged, closed sessions beyond the configured age.
    pub fn expire_closed(self, p: Privacy, now: u64, age: u64, confirmed: bool) -> Result<bool> {
        if !confirmed
            || self.preview.is_none_or(|x| {
                x.dirty || !x.shutdown || now.checked_sub(x.timestamp).is_none_or(|d| d < age)
            })
        {
            return Ok(false);
        }
        self.clear(p, true)?;
        Ok(true)
    }
    /// Synchronous full session barrier. Use a single ordered lane.
    pub fn checkpoint(
        &mut self,
        w: &mut Workspace<'_>,
        p: Privacy,
        ts: u64,
        shutdown: bool,
    ) -> Result<Preview> {
        let info = self.persist(Capture::new(w, p)?, ts, shutdown)?;
        w.generation = info.generation;
        w.schedule = store::Schedule::default();
        for d in w.docs.values_mut() {
            d.protected = (!d.excluded).then(|| d.t.snapshot().version())
        }
        Ok(info)
    }
    pub(crate) fn persist(&mut self, w: Capture, ts: u64, shutdown: bool) -> Result<Preview> {
        let cap = w.privacy.cap()?;
        if self.blocked {
            return Err(Error::Damaged);
        }
        if w.id != self.id {
            return Err(Error::Denied);
        }
        self.verify_slots()?;
        let vault_path = std::fs::canonicalize(&self.base)?;
        if w.roots.iter().any(|(_, root)| vault_path.starts_with(root)) {
            return Err(Error::Denied);
        }
        if self.preview.map_or(0, |x| x.generation) != w.generation {
            return Err(Error::Conflict);
        }
        if self.slots[self.active].metadata()?.len() > cap as u64 {
            return Err(Error::Limit);
        }
        let mut b = Zeroizing::new(serialize(&w, ts, shutdown)?);
        let info = header(&mut Reader(&b), self.id)?;
        let mut nonce = [0; 24];
        getrandom::fill(&mut nonce).map_err(|_| Error::Denied)?;
        XChaCha20Poly1305::new((&*self.key).into())
            .encrypt_in_place(XNonce::from_slice(&nonce), &self.id.to_le_bytes(), &mut *b)
            .map_err(|_| Error::Limit)?;
        let index = 1 - self.active;
        let f = &mut self.slots[index];
        disk::single(f)?;
        self.blocked = true;
        f.rewind()?;
        write_image(f, &nonce, &b, |file, len| {
            file.set_len(len)?;
            file.sync_all()
        })?;
        self.verify_slots().map_err(|_| Error::Uncertain)?;
        self.active = index;
        self.preview = Some(info);
        self.blocked = false;
        Ok(info)
    }
    /// Call regularly with monotonic milliseconds and a separate wall-clock timestamp.
    pub fn tick(
        &mut self,
        w: &mut Workspace<'_>,
        p: Privacy,
        ms: u64,
        ts: u64,
        limits: Thresholds,
        force: bool,
    ) -> Result<Option<Preview>> {
        if w.schedule.due(ms, limits, force) {
            self.checkpoint(w, p, ts, false).map(Some)
        } else {
            Ok(None)
        }
    }
}
impl Workspace<'_> {
    /// Exclude a document before its first checkpoint. Prior generations require explicit clearance.
    pub fn exclude(&mut self, id: DocumentId, excluded: bool) -> Result<()> {
        let d = self.docs.get_mut(&id).ok_or(Error::Missing)?;
        d.excluded = excluded;
        d.protected = None;
        Ok(())
    }
}
fn write_image<W: Write>(
    sink: &mut W,
    nonce: &[u8; 24],
    body: &[u8],
    barrier: impl FnOnce(&mut W, u64) -> io::Result<()>,
) -> Result<()> {
    sink.write_all(nonce)?;
    sink.write_all(body)?;
    sink.flush()?;
    barrier(sink, 24 + body.len() as u64)?;
    Ok(())
}

#[cfg(test)]
mod tests;
