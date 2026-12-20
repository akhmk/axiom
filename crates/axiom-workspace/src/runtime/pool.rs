use super::*;
use std::{
    collections::VecDeque,
    panic::{AssertUnwindSafe, catch_unwind},
};

fn identity() -> Result<u64> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let mut n = NEXT.load(Relaxed);
    loop {
        match NEXT.compare_exchange_weak(
            n,
            n.checked_add(1).ok_or(Failure::Invalid)?,
            Relaxed,
            Relaxed,
        ) {
            Ok(_) => return Ok(n),
            Err(current) => n = current,
        }
    }
}
type Work = Box<dyn FnOnce(&Shared, &Info, Lease) + Send>;
struct Job {
    info: Arc<Info>,
    work: Work,
    lease: Lease,
}
#[derive(Default)]
struct Account {
    slots: usize,
    bytes: usize,
    snapshots: usize,
}
struct Registration {
    scope: Scope,
    live: Arc<AtomicBool>,
    closed: bool,
    usage: Account,
}
#[derive(Default)]
struct Queue {
    exited: usize,
    stopping: bool,
    pressure: bool,
    owners: Vec<Registration>,
    pending: VecDeque<Job>,
    active: Vec<Arc<Info>>,
    stats: Diagnostics,
    last: [Option<Scope>; 3],
}
pub(super) struct Shared {
    q: Mutex<Queue>,
    wake: [Condvar; 3],
    exit: Condvar,
    pub(super) limits: Limits,
}
pub(super) struct Lease {
    shared: Weak<Shared>,
    request: Request,
    cache: bool,
}
impl Drop for Lease {
    fn drop(&mut self) {
        if let Some(s) = self.shared.upgrade() {
            let mut q = s.lock();
            let r = self.request;
            q.stats.bytes -= r.bytes;
            if self.cache {
                q.stats.cache_bytes -= r.bytes
            }
            q.stats.snapshot_bytes -= r.snapshot;
            q.stats.slots -= 1;
            if let Some(i) = q.owners.iter().position(|a| a.scope == r.scope) {
                let a = &mut q.owners[i];
                a.usage.slots -= 1;
                a.usage.bytes -= r.bytes;
                a.usage.snapshots -= r.snapshot;
                if a.closed && a.usage.slots == 0 {
                    q.owners.swap_remove(i);
                }
            }
        }
    }
}
impl Shared {
    fn broadcast(&self) {
        for wake in &self.wake {
            wake.notify_all()
        }
    }
    pub(super) fn cancel(&self, id: TaskId) -> bool {
        let q = self.lock();
        let changed = q.cancel_where(|x| x.id == id) > 0;
        let pending = !q.pending.is_empty();
        drop(q);
        if changed && pending {
            self.broadcast();
        }
        changed
    }
    fn lock(&self) -> MutexGuard<'_, Queue> {
        self.q
            .lock()
            .unwrap_or_else(|_| panic!("runtime metadata invariant violated"))
    }
    fn worker(&self, lane: Lane) {
        loop {
            let job = {
                let mut q = self.lock();
                loop {
                    if let Some(i) = q.pick(lane, self.limits) {
                        if let Some(j) = q.pending.remove(i) {
                            q.last[lane as usize] = Some(j.info.request.scope);
                            j.info.started.store(1, Relaxed);
                            q.active.push(j.info.clone());
                            break j;
                        }
                    }
                    if q.stopping && !q.pending.iter().any(|j| j.info.lane == lane) {
                        return;
                    }
                    q = self.wake[lane as usize]
                        .wait(q)
                        .unwrap_or_else(|_| panic!("poisoned scheduler"));
                }
            };
            (job.work)(self, &job.info, job.lease);
        }
    }
    fn finish<T>(&self, info: &Info, elapsed: Duration, value: &Result<T>) {
        let mut q = self.lock();
        q.active.retain(|x| x.id != info.id);
        let children = q.cancel_where(|x| x.request.parent == Some(info.id));
        let queued = !q.pending.is_empty();
        let stats = &mut q.stats;
        let t = &mut stats.busy[info.lane as usize];
        *t = t.saturating_add(elapsed);
        let count = match value {
            Ok(_) => &mut stats.completed,
            Err(Failure::Cancelled) => &mut stats.cancelled,
            Err(Failure::Timeout) => &mut stats.timed_out,
            Err(_) => &mut stats.failed,
        };
        *count = count.saturating_add(1);
        drop(q);
        if children != 0 {
            self.broadcast()
        } else if queued {
            self.wake[info.lane as usize].notify_one()
        }
    }
}
impl Queue {
    fn reserve(&mut self, r: Request) -> Result<()> {
        let a = &mut self
            .owners
            .iter_mut()
            .find(|a| a.scope == r.scope)
            .ok_or(Failure::Owner)?
            .usage;
        a.slots += 1;
        a.bytes += r.bytes;
        a.snapshots += r.snapshot;
        self.stats.slots += 1;
        self.stats.bytes += r.bytes;
        self.stats.snapshot_bytes += r.snapshot;
        Ok(())
    }
    fn all(&self) -> impl Iterator<Item = &Info> {
        self.active
            .iter()
            .map(AsRef::as_ref)
            .chain(self.pending.iter().map(|j| j.info.as_ref()))
    }
    fn cancel_where(&self, predicate: impl Fn(&Info) -> bool) -> usize {
        let n = self
            .all()
            .filter(|x| predicate(x) && x.stop(CANCEL))
            .count();
        if n == 0 {
            return 0;
        }
        // Only running jobs can have children. Walk them in admission order,
        // then visit the bounded pending list once.
        while self
            .active
            .iter()
            .filter(|x| x.phase.load(Relaxed) == LIVE)
            .any(|x| {
                x.request.parent.is_some_and(|id| {
                    self.active
                        .iter()
                        .any(|p| p.id == id && p.phase.load(Relaxed) != LIVE)
                }) && x.stop(CANCEL)
            })
        {}
        for child in &self.pending {
            if child.info.request.parent.is_some_and(|id| {
                self.active
                    .iter()
                    .any(|p| p.id == id && p.phase.load(Relaxed) != LIVE)
            }) {
                child.info.stop(CANCEL);
            }
        }
        n
    }
    fn pick(&self, lane: Lane, l: Limits) -> Option<usize> {
        if lane == Lane::Storage {
            return self.pending.iter().position(|j| j.info.lane == lane);
        }
        let now = Instant::now();
        let n = if lane == Lane::Cpu { l.cpu } else { l.reads };
        let active = || self.active.iter().filter(|x| x.lane == lane);
        let bulk = active()
            .filter(|x| x.request.priority >= Priority::Background)
            .count();
        let maintenance = active().any(|x| x.request.priority == Priority::Maintenance);
        let max_bulk = if self.pressure {
            1
        } else {
            n.saturating_sub(1).max(1)
        };
        let mut best = None;
        for (i, j) in self.pending.iter().enumerate() {
            let x = &j.info;
            if x.lane != lane {
                continue;
            }
            if x.check(now).is_err() {
                return Some(i);
            }
            let r = x.request;
            if r.latest.is_some()
                && active().any(|a| {
                    a.request.latest == r.latest
                        && a.request.scope == r.scope
                        && a.request.document == r.document
                        && a.request.group == r.group
                })
                || active().filter(|a| a.request.scope == r.scope).count() >= l.concurrency
                || r.priority >= Priority::Background && bulk >= max_bulk
                || r.priority == Priority::Maintenance && maintenance
            {
                continue;
            }
            let age = now.saturating_duration_since(x.created).as_millis() / 100;
            let rank = (r.priority as u128).saturating_sub(age);
            // Once aged to the top, oldest first even for a busy owner.
            let score = (
                rank,
                age == 0 && self.last[lane as usize] == Some(r.scope),
                i,
            );
            if best.is_none_or(|b| score < b) {
                best = Some(score)
            }
        }
        best.map(|b| b.2)
    }
    fn admit(&mut self, l: Limits, lane: Lane, r: &mut Request) -> Result<()> {
        if self.stopping {
            return Err(Failure::Stopping);
        }
        let a = self
            .owners
            .iter()
            .find(|a| a.scope == r.scope && !a.closed)
            .ok_or(Failure::Owner)?;
        if let Some(p) = r.parent {
            let parent = self
                .active
                .iter()
                .find(|x| x.id == p)
                .ok_or(Failure::Owner)?;
            let pr = parent.request;
            parent.check(Instant::now())?;
            if parent.phase.load(Relaxed) != LIVE
                || pr.scope != r.scope
                || pr.document.is_some() && pr.document != r.document
                || pr.group.is_some() && pr.group != r.group
                || r.priority < pr.priority
            {
                return Err(Failure::Owner);
            }
            if let Some(d) = pr.deadline {
                r.deadline = Some(r.deadline.map_or(d, |own| own.min(d)))
            }
        }
        if r.deadline.is_some_and(|d| d <= Instant::now()) {
            return Err(Failure::Timeout);
        }
        let reserve = usize::from(lane != Lane::Storage)
            + usize::from(r.priority >= Priority::Background && l.per_workspace > 2);
        if self.stats.slots >= l.slots - reserve || a.usage.slots >= l.per_workspace - reserve {
            return Err(Failure::Full);
        }
        let bytes = self
            .stats
            .bytes
            .checked_add(r.bytes)
            .ok_or(Failure::Memory)?;
        if bytes > l.bytes
            || a.usage.bytes + r.bytes > l.bytes - l.bytes / 4
            || r.priority >= Priority::Background && (bytes > l.soft || self.pressure)
        {
            return Err(Failure::Memory);
        }
        Ok(())
    }
}
impl Runtime {
    pub(super) fn cache_lease(
        &self,
        scope: Scope,
        bytes: usize,
    ) -> Result<(Lease, Arc<AtomicBool>)> {
        let mut q = self.shared.lock();
        let mut r = Request::new(scope, Priority::Background);
        r.bytes = bytes;
        q.admit(self.shared.limits, Lane::Cpu, &mut r)?;
        let live = q
            .owners
            .iter()
            .find(|a| a.scope == scope)
            .ok_or(Failure::Owner)?
            .live
            .clone();
        q.reserve(r)?;
        q.stats.cache_bytes += bytes;
        Ok((
            Lease {
                shared: Arc::downgrade(&self.shared),
                request: r,
                cache: true,
            },
            live,
        ))
    }
    pub(super) fn cancel_reads(&self, scope: Scope) {
        self.shared
            .lock()
            .cancel_where(|x| x.request.scope == scope && x.lane != Lane::Storage);
        self.shared.broadcast();
    }
    /// Start fixed workers or unwind partial startup.
    pub fn new(limits: Limits) -> Result<Self> {
        Self::start(limits, None)
    }
    fn start(l: Limits, fail: Option<usize>) -> Result<Self> {
        if !(1..=32).contains(&l.cpu)
            || !(1..=16).contains(&l.reads)
            || !(3..=4096).contains(&l.slots)
            || !(2..l.slots).contains(&l.per_workspace)
            || l.concurrency == 0
            || l.soft > l.bytes
            || l.bytes == 0
        {
            return Err(Failure::Invalid);
        }
        let mut rt = Self {
            shared: Arc::new(Shared {
                q: Mutex::default(),
                wake: std::array::from_fn(|_| Condvar::new()),
                exit: Condvar::new(),
                limits: l,
            }),
            workers: vec![],
            owner: std::marker::PhantomData,
        };
        for lane in [Lane::Storage]
            .into_iter()
            .chain(std::iter::repeat_n(Lane::Read, l.reads))
            .chain(std::iter::repeat_n(Lane::Cpu, l.cpu))
        {
            let shared = rt.shared.clone();
            if fail == Some(rt.workers.len()) {
                return Err(Failure::Worker);
            }
            rt.workers.push(
                thread::Builder::new()
                    .name(format!("axiom-{lane:?}"))
                    .spawn(move || {
                        let _signal = Exit(&shared);
                        shared.worker(lane)
                    })
                    .map_err(|_| Failure::Worker)?,
            );
        }
        Ok(rt)
    }
    /// Register one workspace. A closed registration cannot be revived.
    pub fn open(&self, domain: u128) -> Result<Scope> {
        self.register(domain).map(|(s, _)| s)
    }
    pub(super) fn register(&self, domain: u128) -> Result<(Scope, Arc<AtomicBool>)> {
        let mut q = self.shared.lock();
        if q.stopping {
            return Err(Failure::Stopping);
        }
        if domain == 0 || q.owners.iter().any(|a| a.scope.domain == domain) {
            return Err(Failure::Owner);
        }
        if q.owners.len() >= self.shared.limits.slots {
            return Err(Failure::Full);
        }
        let scope = Scope {
            domain,
            epoch: identity()?,
        };
        let live = Arc::new(AtomicBool::new(true));
        q.owners.push(Registration {
            scope,
            live: live.clone(),
            closed: false,
            usage: Account::default(),
        });
        Ok((scope, live))
    }
    /// Invalidate future submissions and cancel queued and cooperative work.
    /// Drain any irrevocable receipts before disposing of the workspace.
    pub fn close(&self, scope: Scope) -> Result<()> {
        let mut q = self.shared.lock();
        let i = q
            .owners
            .iter()
            .position(|a| a.scope == scope && !a.closed)
            .ok_or(Failure::Owner)?;
        q.owners[i].closed = true;
        q.owners[i]
            .live
            .store(false, std::sync::atomic::Ordering::Release);
        if q.owners[i].usage.slots == 0 {
            q.owners.swap_remove(i);
        }
        q.cancel_where(|x| x.request.scope == scope);
        drop(q);
        self.shared.broadcast();
        Ok(())
    }
    /// Stop existing work for one document, leaving later submissions possible.
    pub fn cancel_document(&self, s: Scope, d: DocumentId) -> usize {
        self.shared
            .lock()
            .cancel_where(|x| x.request.scope == s && x.request.document == Some(d))
    }
    /// Cancel a host-owned group.
    pub fn cancel_group(&self, s: Scope, g: Group) -> usize {
        self.shared
            .lock()
            .cancel_where(|x| x.request.scope == s && x.request.group == Some(g))
    }
    /// Cancel one admission and its descendants.
    pub fn cancel(&self, s: Scope, id: TaskId) -> bool {
        self.shared
            .lock()
            .cancel_where(|x| x.request.scope == s && x.id == id)
            > 0
    }
    /// Restrict new bulk work. Existing writes remain protected.
    pub fn pressure(&self, on: bool) {
        self.shared.lock().pressure = on
    }
    /// Estimate active and retained resources for a single registration.
    pub fn usage(&self, s: Scope) -> Result<(usize, usize, usize)> {
        let q = self.shared.lock();
        let a = &q
            .owners
            .iter()
            .find(|a| a.scope == s && !a.closed)
            .ok_or(Failure::Owner)?
            .usage;
        Ok((a.slots, a.bytes, a.snapshots))
    }
    /// Snapshot of bounded, content-free counters.
    pub fn diagnostics(&self) -> Diagnostics {
        let q = self.shared.lock();
        let mut d = q.stats;
        d.queued = q.pending.len();
        for x in &q.active {
            d.running[x.lane as usize] += 1
        }
        if let Some(j) = q.pending.front() {
            d.oldest = j.info.created.elapsed()
        }
        d
    }
    pub(super) fn stale(&self) -> Failure {
        let mut q = self.shared.lock();
        q.stats.stale = q.stats.stale.saturating_add(1);
        Failure::Stale
    }
    /// Submit a trusted pure CPU operation.
    pub fn cpu<T: Send + 'static>(
        &self,
        r: Request,
        f: impl FnOnce(&Context<'_>) -> Result<T> + Send + 'static,
    ) -> Result<Handle<T>> {
        self.enqueue(Lane::Cpu, r, f)
    }
    /// Submit a trusted blocking read, never a file publication.
    pub fn read<T: Send + 'static>(
        &self,
        r: Request,
        f: impl FnOnce(&Context<'_>) -> Result<T> + Send + 'static,
    ) -> Result<Handle<T>> {
        self.enqueue(Lane::Read, r, f)
    }
    pub(super) fn enqueue<T: Send + 'static>(
        &self,
        lane: Lane,
        r: Request,
        f: impl FnOnce(&Context<'_>) -> Result<T> + Send + 'static,
    ) -> Result<Handle<T>> {
        self.submit(lane, r, false, f)
    }
    /// Strict try-admission for input producers. Never waits for a queue lock or capacity.
    pub fn try_submit<T: Send + 'static>(
        &self,
        lane: Lane,
        r: Request,
        f: impl FnOnce(&Context<'_>) -> Result<T> + Send + 'static,
    ) -> Result<Handle<T>> {
        if lane == Lane::Storage || r.latest.is_some() {
            return Err(Failure::Invalid);
        }
        self.submit(lane, r, true, f)
    }
    fn submit<T: Send + 'static>(
        &self,
        lane: Lane,
        mut r: Request,
        immediate: bool,
        f: impl FnOnce(&Context<'_>) -> Result<T> + Send + 'static,
    ) -> Result<Handle<T>> {
        let (sender, receiver) = mpsc::sync_channel(1);
        let work: Work = Box::new(move |shared, info, lease| {
            let start = Instant::now();
            let result = catch_unwind(AssertUnwindSafe(|| {
                info.check(start)?;
                f(&Context(info))
            }))
            .unwrap_or(Err(Failure::Worker));
            let _ = info.check(Instant::now());
            let phase = info.phase.swap(DONE, Relaxed);
            let result = if matches!(result, Err(Failure::Worker)) {
                result
            } else {
                reason(phase).and(result)
            };
            let elapsed = start.elapsed();
            shared.finish(info, elapsed, &result);
            let lease = result.is_ok().then_some(lease);
            let report = Report {
                id: info.id,
                queued: start.saturating_duration_since(info.created),
                elapsed,
                result,
            };
            // The sole receiver records abandonment even if this send already succeeded.
            let _ = sender.try_send((report, lease));
        });
        let mut q = if immediate {
            self.shared.q.try_lock().map_err(|e| match e {
                std::sync::TryLockError::WouldBlock => Failure::Contended,
                std::sync::TryLockError::Poisoned(_) => Failure::Worker,
            })?
        } else {
            self.shared.lock()
        };
        if let Err(e) = q.admit(self.shared.limits, lane, &mut r) {
            q.stats.rejected = q.stats.rejected.saturating_add(1);
            return Err(e);
        }
        let info = Arc::new(Info {
            id: TaskId(identity()?),
            request: r,
            lane,
            created: Instant::now(),
            phase: AtomicU8::new(LIVE),
            started: AtomicU8::new(0),
            progress: AtomicU64::new(0),
        });
        let superseded = if let Some(k) = r.latest {
            let same = |x: &Info| {
                x.lane == lane
                    && x.request.scope == r.scope
                    && x.request.document == r.document
                    && x.request.group == r.group
                    && x.request.latest == Some(k)
            };
            q.cancel_where(same);
            q.pending
                .iter()
                .position(|j| same(&j.info))
                .and_then(|i| q.pending.remove(i))
        } else {
            None
        };
        q.reserve(r)?;
        q.pending.push_back(Job {
            info: info.clone(),
            work,
            lease: Lease {
                cache: false,
                shared: Arc::downgrade(&self.shared),
                request: r,
            },
        });
        drop(q);
        self.shared.wake[lane as usize].notify_one();
        if let Some(old) = superseded {
            (old.work)(&self.shared, &old.info, old.lease)
        }
        Ok(Handle {
            consumed: std::cell::Cell::new(false),
            info,
            receiver,
            shared: Arc::downgrade(&self.shared),
        })
    }
    /// Revoke admission. Drain storage FIFO, cancel other work.
    pub fn stop(&self) {
        let mut q = self.shared.lock();
        q.stopping = true;
        q.cancel_where(|x| x.lane != Lane::Storage);
        drop(q);
        self.shared.broadcast()
    }
    /// Bounded host wait. False keeps worker ownership for another attempt.
    pub fn shutdown(&mut self, limit: Duration) -> Result<bool> {
        let start = Instant::now();
        self.stop();
        let (guard, _) = self
            .shared
            .exit
            .wait_timeout_while(
                self.shared.lock(),
                limit.saturating_sub(start.elapsed()),
                |q| q.exited < self.workers.len(),
            )
            .map_err(|_| Failure::Worker)?;
        drop(guard);
        // A thread can still run thread-local destructors after signalling.
        while self.workers.iter().any(|w| !w.is_finished()) {
            if start.elapsed() >= limit {
                return Ok(false);
            }
            thread::yield_now();
        }
        self.join()
    }
    fn join(&mut self) -> Result<bool> {
        let mut failed = false;
        for w in self.workers.drain(..) {
            failed |= w.join().is_err()
        }
        if failed {
            Err(Failure::Worker)
        } else {
            Ok(true)
        }
    }
}
struct Exit<'a>(&'a Shared);
impl Drop for Exit<'_> {
    fn drop(&mut self) {
        if let Ok(mut q) = self.0.q.lock() {
            q.exited += 1;
            self.0.exit.notify_one()
        }
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        self.stop();
        let _ = self.join();
    }
}
impl Shared {
    pub(super) fn abandoned(&self) {
        let mut q = self.lock();
        q.stats.abandoned = q.stats.abandoned.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deadline_and_commit_have_one_winner() -> Result<()> {
        let mut rt = Runtime::new(Limits::compact())?;
        let mut r = Request::new(rt.open(4)?, Priority::User);
        let wait = Duration::from_secs(10);
        let deadline = Instant::now() + wait;
        r.deadline = Some(deadline);
        let timed = rt.cpu(r, move |c| {
            c.0.check(deadline)?;
            Ok(1)
        })?;
        assert_eq!(
            timed.wait(wait)?.ok_or(Failure::Timeout)?.result,
            Err(Failure::Timeout)
        );
        let (ready, start) = mpsc::sync_channel(1);
        let (release, gate) = mpsc::sync_channel(1);
        let first = rt.enqueue(Lane::Storage, r, move |ctx| {
            ctx.commit()?;
            ready.send(()).map_err(|_| Failure::Disconnected)?;
            gate.recv_timeout(wait).map_err(|_| Failure::Timeout)?;
            ctx.0.check(deadline)?;
            Ok(1)
        })?;
        start.recv_timeout(wait).map_err(|_| Failure::Timeout)?;
        assert!(!first.cancel());
        let second = rt.enqueue(Lane::Storage, r, |c| {
            c.commit()?;
            Ok(2)
        })?;
        assert_eq!(second.state(), State::Queued);
        rt.stop();
        release.send(()).map_err(|_| Failure::Disconnected)?;
        assert!(rt.shutdown(wait)?);
        assert_eq!(first.wait(wait)?.ok_or(Failure::Timeout)?.result, Ok(1));
        assert_eq!(second.wait(wait)?.ok_or(Failure::Timeout)?.result, Ok(2));
        assert_eq!(rt.diagnostics().timed_out, 1);
        Ok(())
    }
    #[test]
    fn scoped_cache_releases_and_never_crosses_versions() -> Result<()> {
        let mut rt = Runtime::new(Limits::compact())?;
        let s = rt.open(5)?;
        let mut cache = rt.cache(s, 512)?;
        let v = crate::TextBuffer::new().map_err(Error::from)?.version();
        let d = DocumentId(1);
        cache.put(d, v, 2, 37, 256)?;
        assert_eq!(cache.get(d, v, 2), Some(&37));
        assert_eq!(cache.get(d, v, 3), None);
        assert_eq!(
            cache.get(
                d,
                crate::TextBuffer::new().map_err(Error::from)?.version(),
                2
            ),
            None
        );
        assert_eq!(cache.put(d, v, 2, 19, usize::MAX), Err(Failure::Memory));
        cache.put(DocumentId(2), v, 2, 38, 256)?;
        assert_eq!(cache.get(d, v, 2), None);
        assert_eq!(rt.diagnostics().cache_bytes, 512);
        rt.close(s)?;
        assert_eq!(cache.get(DocumentId(2), v, 2), None);
        drop(cache);
        assert_eq!(rt.diagnostics().bytes, 0);
        assert!(rt.shutdown(Duration::from_secs(10))?);
        Ok(())
    }
    #[test]
    fn foreground_does_not_wait_for_queue_lock() -> Result<()> {
        let rt = Runtime::new(Limits::compact())?;
        let r = Request::new(rt.open(8)?, Priority::Interactive);
        let _lock = rt.shared.lock();
        assert!(matches!(
            rt.try_submit(Lane::Cpu, r, |_| Ok(())),
            Err(Failure::Contended)
        ));
        Ok(())
    }
    #[test]
    fn partial_startup_joins_workers() {
        assert!(matches!(
            Runtime::start(Limits::compact(), Some(1)),
            Err(Failure::Worker)
        ));
    }
}
