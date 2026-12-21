//! Two independent protected streams owned exclusively by the host.
//! Synchronization, protection at rest and path safety are host obligations.
use super::{Entry, NodeId};
use super::{Fault, Key, Result, Timeline, codec};
use crate::BufferId;
use std::sync::Arc;
type Record = (NodeId, Option<NodeId>, Option<Arc<Entry>>);
/// Immutable checkpoint input. Keep private and charge while queued.
pub struct Frozen {
    key: Key,
    header: [u64; 4],
    base: crate::Snapshot,
    records: Vec<Record>,
}
impl Frozen {
    /// Capture node pointers without copying patch text or closing a typing group.
    pub fn capture(t: &Timeline<'_>, policy: Policy) -> Result<Self> {
        policy.capacity()?;
        Ok(Self {
            key: t.key,
            header: [1, t.root.0, t.current.0, t.high],
            base: t.checkpoint.clone(),
            records: t
                .nodes
                .iter()
                .map(|(&id, v)| (id, v.selected, v.body.clone()))
                .collect(),
        })
    }
    /// Encode with the same checked format as the foreground store.
    pub fn encode(&self, policy: Policy) -> Result<Vec<u8>> {
        codec::image(
            self.key,
            self.header,
            &self.base,
            self.records
                .iter()
                .map(|(id, child, body)| (*id, *child, body.as_deref())),
            policy.capacity()?,
        )
    }
}
/// Serialize one trusted session view using history selection format 1.
pub fn pack_view(view: &crate::cursor::SelectionSet) -> Result<Vec<u8>> {
    codec::pack(view)
}
/// Recheck every persisted cursor against the recovered text before attaching.
pub fn unpack_view(s: &crate::Snapshot, bytes: &[u8]) -> Result<crate::cursor::SelectionSet> {
    codec::unpack(s, bytes)
}
use std::io::{self, Read, Seek, SeekFrom, Write};

/// One ordered checkpoint lane. Tick from a host timer even during continuous typing.
/// After a failed barrier retain this schedule and reconcile the store before retrying.
#[derive(Default)]
pub struct Schedule {
    first_ms: Option<u64>,
    changes: u64,
    bytes: u64,
}
/// Thresholds count from the first outstanding change, never from the last key.
#[derive(Clone, Copy)]
pub struct Thresholds {
    /// Maximum target delay under healthy storage.
    pub delay_ms: u64,
    /// Number of changes before early checkpoint.
    pub changes: u64,
    /// Cumulative touched bytes before early checkpoint.
    pub bytes: u64,
}
impl Default for Thresholds {
    fn default() -> Self {
        Self {
            delay_ms: 5000,
            changes: 128,
            bytes: 1 << 20,
        }
    }
}
impl Schedule {
    /// Account for a committed change on a monotonic session clock.
    pub fn changed(&mut self, now_ms: u64, bytes: u64) {
        self.first_ms.get_or_insert(now_ms);
        self.changes = self.changes.saturating_add(1);
        self.bytes = self.bytes.saturating_add(bytes);
    }
    /// An explicit lifecycle barrier or clock regression forces pending work due.
    pub fn due(&self, now_ms: u64, limits: Thresholds, force: bool) -> bool {
        self.first_ms.is_some_and(|start| {
            force
                || now_ms
                    .checked_sub(start)
                    .is_none_or(|d| d >= limits.delay_ms)
                || self.changes >= limits.changes
                || self.bytes >= limits.bytes
        })
    }
    /// Run a synchronous ordered barrier if due. No acknowledgement on failure.
    pub fn tick<T, E>(
        &mut self,
        now_ms: u64,
        limits: Thresholds,
        force: bool,
        barrier: impl FnOnce() -> std::result::Result<T, E>,
    ) -> std::result::Result<Option<T>, E> {
        if !self.due(now_ms, limits, force) {
            return Ok(None);
        }
        let value = barrier()?;
        *self = Self::default();
        Ok(Some(value))
    }
}

/// Effective intersection of policies supplied by the trusted host.
#[derive(Default, Clone, Copy)]
pub struct Policy {
    /// Global opt-in.
    pub enabled: bool,
    /// Workspace permits retention.
    pub workspace: bool,
    /// Document is eligible.
    pub document: bool,
    /// The host verified private, independently durable and protected slots.
    pub protected: bool,
    /// Total logical bytes permitted across both slots. Hard ceiling 512 MiB.
    pub bytes: usize,
}
impl Policy {
    fn capacity(self) -> Result<usize> {
        if !(self.enabled && self.workspace && self.document && self.protected) {
            return Err(Fault::Disabled);
        }
        if !(256..=512 << 20).contains(&self.bytes) {
            return Err(Fault::Limit);
        }
        Ok(self.bytes / 2)
    }
}
/// Status after reading both slots. A damaged sibling requires acknowledgement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recovery {
    /// Both slots are empty.
    Empty,
    /// The latest valid generation matches the supplied document.
    Restored,
    /// One slot failed framing or checksum checks. No automatic overwrites.
    DamagedSibling,
}
/// Storage statistics. No paths, deleted text or historical selections.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Status {
    /// Last successfully confirmed generation.
    pub generation: u64,
    /// Logical size at last successful read or synchronization.
    pub bytes: u64,
    /// Inspect before overwriting a damaged sibling.
    pub recovery: Recovery,
}
/// Exclusive storage capability. Never duplicate handles or open a parallel writer.
/// The barrier must truncate to exactly the given length and synchronize the slot.
pub struct Store<S> {
    slots: [S; 2],
    barrier: fn(&mut S, u64) -> io::Result<()>,
    active: usize,
    sizes: [u64; 2],
    generation: u64,
    recovery: Recovery,
    buffer: BufferId,
    key: Key,
    poisoned: bool,
}
impl<S: Read + Write + Seek> Store<S> {
    /// Validate both slots. Install a graph only after successful full replay and
    /// exact byte comparison. An error leaves the supplied timeline unchanged.
    pub fn open(
        t: &mut Timeline<'_>,
        slots: [S; 2],
        policy: Policy,
        barrier: fn(&mut S, u64) -> io::Result<()>,
    ) -> Result<Self> {
        let cap = policy.capacity()?;
        let mut store = Self {
            slots,
            barrier,
            active: 1,
            sizes: [0; 2],
            generation: 0,
            recovery: Recovery::Empty,
            buffer: t.snapshot().version().id(),
            key: t.key,
            poisoned: false,
        };
        let mut newest = None;
        let mut damaged = false;
        for (i, s) in store.slots.iter_mut().enumerate() {
            let n = s.seek(SeekFrom::End(0))?;
            store.sizes[i] = n;
            if n == 0 {
                continue;
            }
            if n > cap as u64 {
                return Err(Fault::Limit);
            }
            s.rewind()?;
            let mut bytes = vec![0; n as usize];
            s.read_exact(&mut bytes)?;
            match codec::inspect(&bytes, t.key) {
                Err(Fault::Corrupt) => damaged = true,
                Err(other) => return Err(other),
                Ok(g) if g == store.generation => return Err(Fault::Conflict),
                Ok(g) if g > store.generation => {
                    store.active = i;
                    store.generation = g;
                    newest = Some(bytes);
                }
                Ok(_) => {}
            }
        }
        if let Some(image) = newest {
            codec::install(t, &image)?;
            store.recovery = if damaged {
                Recovery::DamagedSibling
            } else {
                Recovery::Restored
            };
        } else if damaged {
            return Err(Fault::Corrupt);
        }
        Ok(store)
    }
    /// Inspect the last acknowledged state. A failed write requires reopening.
    pub fn status(&self) -> Status {
        Status {
            generation: self.generation,
            bytes: self.sizes.iter().sum(),
            recovery: self.recovery,
        }
    }
    /// Explicit host acknowledgement after preserving any damaged evidence.
    pub fn allow_repair(&mut self) {
        if self.recovery == Recovery::DamagedSibling {
            self.recovery = Recovery::Restored
        }
    }
    /// Explicitly persist a complete bounded image. Never called from typing.
    /// A write or synchronization failure poisons this handle until reopened.
    pub fn commit(&mut self, t: &Timeline<'_>, policy: Policy) -> Result<Status> {
        let cap = policy.capacity()?;
        if t.key != self.key || t.snapshot().version().id() != self.buffer {
            return Err(Fault::Identity);
        }
        if self.poisoned || self.recovery == Recovery::DamagedSibling {
            return Err(Fault::Conflict);
        }
        if self.sizes[self.active] > cap as u64 {
            return Err(Fault::Limit);
        }
        let next = self.generation.checked_add(1).ok_or(Fault::Limit)?;
        let image = codec::encode(t, next, cap)?;
        let i = 1 - self.active;
        self.poisoned = true;
        let s = &mut self.slots[i];
        s.rewind()?;
        s.write_all(&image)?;
        s.flush()?;
        (self.barrier)(s, image.len() as u64)?;
        self.sizes[i] = image.len() as u64;
        self.generation = next;
        self.active = i;
        self.recovery = Recovery::Restored;
        self.poisoned = false;
        Ok(self.status())
    }
    /// Stop future commits and return the host's streams unmodified.
    pub fn disable(self) -> [S; 2] {
        self.slots
    }
    /// Retire an acknowledged, closed history pair using trusted wall-clock age.
    /// Never apply to a live document, recovery copy, damaged or uncertain pair.
    pub fn expire_closed(
        &mut self,
        age: std::time::Duration,
        retention: std::time::Duration,
        acknowledged: bool,
    ) -> Result<bool> {
        if !acknowledged || age < retention {
            return Ok(false);
        }
        if self.poisoned || self.recovery != Recovery::Restored {
            return Err(Fault::Conflict);
        }
        self.poisoned = true;
        for i in [1 - self.active, self.active] {
            (self.barrier)(&mut self.slots[i], 0)?;
            self.sizes[i] = 0;
        }
        self.recovery = Recovery::Empty;
        Ok(true)
    }
    /// Explicit, irreversible logical deletion by the exclusive host. A failure
    /// may leave one slot intact. Does not modify the current document.
    pub fn erase(mut self) -> Result<[S; 2]> {
        for i in [1 - self.active, self.active] {
            (self.barrier)(&mut self.slots[i], 0)?
        }
        Ok(self.slots)
    }
}
/// Measure or export a protected image through an authorized host only.
/// Contains deleted source. Never log the returned bytes.
pub fn checkpoint(t: &Timeline<'_>, policy: Policy) -> Result<Vec<u8>> {
    codec::encode(t, 1, policy.capacity()?)
}
/// Validate a standalone checkpoint into an empty timeline for a reopened document.
pub fn restore(t: &mut Timeline<'_>, policy: Policy, image: &[u8]) -> Result<()> {
    if image.len() > policy.capacity()? {
        return Err(Fault::Limit);
    }
    codec::install(t, image)
}
