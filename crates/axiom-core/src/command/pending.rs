//! One host-owned deferred intent, with no worker, queue or editor lock.
use super::{Budget, Failure, Plan, Receipt, Session};
use crate::TextBuffer;
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

/// A worker may report progress but cannot alter the plan, origin or grants.
/// Only the latest value is retained, even if the host stops polling.
#[derive(Clone)]
pub struct Progress {
    done: Arc<AtomicU32>,
    total: u32,
    budget: Budget,
}
impl Progress {
    /// Report completed units. Out-of-order reports cannot rewind the counter.
    pub fn report(&self, completed: u32) -> Result<(), Failure> {
        self.budget.check()?;
        if completed > self.total {
            return Err(Failure::Arguments);
        }
        self.done.fetch_max(completed, Ordering::Relaxed);
        Ok(())
    }
    /// Progress is advisory. Even 100% does not mean the edit committed.
    pub fn read(&self) -> (u32, u32) {
        (self.done.load(Ordering::Relaxed), self.total)
    }
}
/// One-shot completion authority kept by the original trusted host.
/// Dropping it discards the intent. Share only Progress with a worker.
pub struct Pending<'a> {
    plan: Plan<'a>,
    progress: Progress,
}
impl<'a> Plan<'a> {
    /// Retain the original checked request across a wait. Never retain a writer.
    pub fn defer(self, budget: Budget, total: u32) -> Result<Pending<'a>, Failure> {
        budget.check()?;
        if total == 0 {
            return Err(Failure::Arguments);
        }
        Ok(Pending {
            plan: self,
            progress: Progress {
                done: Arc::new(AtomicU32::new(0)),
                total,
                budget,
            },
        })
    }
}
impl Pending<'_> {
    /// Clone a bounded reporter for one prerequisite operation.
    pub fn progress(&self) -> Progress {
        self.progress.clone()
    }
    /// Request cancellation. Completion remains the authoritative outcome.
    pub fn cancel(&self) {
        self.progress.budget.cancel()
    }
    /// Consume a worker result exactly once. Even successful prerequisites must
    /// re-enter ordinary authorization with the original view and version.
    pub fn complete(
        self,
        session: &mut Session<'_>,
        writer: &mut TextBuffer,
        result: Result<(), Failure>,
    ) -> Result<Receipt, Failure> {
        self.progress.budget.check()?;
        result?;
        session.apply(writer, self.plan, &self.progress.budget)
    }
}
