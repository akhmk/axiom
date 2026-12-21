//! Small, single-service cache for reconstructable document results only.
use super::*;
use axiom_core::Version;
use std::collections::VecDeque;

struct Item<T> {
    document: DocumentId,
    version: Version,
    config: u64,
    charge: usize,
    value: T,
}
/// FIFO by insertion with at most one value per document and 256 entries.
/// One workspace registration owns the reservation. Drop on pressure or close.
pub struct Cache<T> {
    _lease: Lease,
    live: Arc<AtomicBool>,
    items: VecDeque<Item<T>>,
    capacity: usize,
    used: usize,
}
impl Runtime {
    /// Charge the full cache capacity before accepting any values.
    pub fn cache<T>(&self, scope: Scope, capacity: usize) -> Result<Cache<T>> {
        if capacity < size_of::<Item<T>>() {
            return Err(Failure::Memory);
        }
        let (lease, live) = self.cache_lease(scope, capacity)?;
        Ok(Cache {
            _lease: lease,
            live,
            items: VecDeque::new(),
            capacity,
            used: 0,
        })
    }
}
impl<T> Cache<T> {
    /// Require the exact buffer revision and service configuration.
    pub fn get(&self, id: DocumentId, v: Version, config: u64) -> Option<&T> {
        if !self.live.load(std::sync::atomic::Ordering::Acquire) {
            return None;
        }
        self.items
            .iter()
            .find(|x| x.document == id && x.version == v && x.config == config)
            .map(|x| &x.value)
    }
    /// Pass heap weight in addition to inline size. Eviction drops values on this thread.
    pub fn put(
        &mut self,
        id: DocumentId,
        v: Version,
        config: u64,
        value: T,
        heap: usize,
    ) -> Result<()> {
        if !self.live.load(std::sync::atomic::Ordering::Acquire) {
            return Err(Failure::Owner);
        }
        let charge = heap
            .checked_add(size_of::<Item<T>>())
            .filter(|n| *n <= self.capacity)
            .ok_or(Failure::Memory)?;
        self.invalidate(id);
        while self.items.len() >= 256 || self.used > self.capacity - charge {
            self.used -= self.items.pop_front().ok_or(Failure::Invalid)?.charge;
        }
        self.items.push_back(Item {
            document: id,
            version: v,
            config,
            charge,
            value,
        });
        self.used += charge;
        Ok(())
    }
    /// Invalidate before releasing or rebinding a document.
    pub fn invalidate(&mut self, id: DocumentId) {
        if let Some(i) = self.items.iter().position(|x| x.document == id) {
            self.used -= self.items[i].charge;
            self.items.remove(i);
        }
    }
    /// Estimated value weight within the reservation.
    pub fn used(&self) -> usize {
        self.used
    }
}
