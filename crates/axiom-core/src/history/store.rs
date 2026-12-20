//! Two independent protected streams owned exclusively by the host.
//! Synchronization, protection at rest and path safety are host obligations.
use super::{Fault, Key, Result, Timeline, codec};
use crate::BufferId;
use std::io::{self, Read, Seek, SeekFrom, Write};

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
