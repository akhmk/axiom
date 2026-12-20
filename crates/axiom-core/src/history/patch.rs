use super::{Fault, Result};
use crate::{Byte, ChangeSet, Edit, MAX_BYTES, Snapshot, TextBuffer};

#[derive(Clone)]
pub(super) struct Patch {
    pub old: usize,
    pub new: usize,
    pub removed: String,
    pub inserted: String,
}
#[derive(Clone)]
pub(super) struct Batch(pub Vec<Patch>);
fn copy(slice: crate::TextSlice<'_>) -> String {
    let mut text = String::with_capacity(slice.len_bytes());
    text.extend(slice.chunks());
    text
}
impl Batch {
    pub fn capture(a: &Snapshot, b: &Snapshot, delta: &ChangeSet) -> Result<Self> {
        a.require(delta.before())?;
        b.require(delta.after())?;
        let mut edits: Vec<Patch> = Vec::with_capacity(delta.changes().len());
        let mut rest = delta.changes().iter().peekable();
        while let Some(c) = rest.next() {
            let (mut lo, mut hi) = (c.old.start.0, c.old.end.0);
            let (mut start, mut end) = (c.new.start.0, c.new.end.0);
            // An inverse cannot start twice at the same point, or bisect
            // a CRLF formed by adjacent edits. Coalesce those seams first.
            while let Some(next) = rest
                .next_if(|d| d.old.start.0 == hi && (start == end || b.check(Byte(end)).is_err()))
            {
                hi = next.old.end.0;
                end = next.new.end.0;
            }
            if matches!(b.check(Byte(start)), Err(crate::Error::SplitCrLf(_))) {
                lo = lo.checked_sub(1).ok_or(Fault::Corrupt)?;
                start -= 1;
            }
            if matches!(b.check(Byte(end)), Err(crate::Error::SplitCrLf(_))) {
                hi += 1;
                end += 1;
            }
            if edits.last().is_some_and(|p| p.new == start) {
                lo = edits.pop().ok_or(Fault::Corrupt)?.old;
            }
            edits.push(Patch {
                old: lo,
                new: start,
                removed: copy(a.slice(Byte(lo)..Byte(hi))?),
                inserted: copy(b.slice(Byte(start)..Byte(end))?),
            });
        }
        Ok(Self(edits))
    }
    pub fn cost(&self) -> usize {
        self.0.capacity() * size_of::<Patch>()
            + self
                .0
                .iter()
                .map(|p| p.removed.capacity() + p.inserted.capacity())
                .sum::<usize>()
    }
    pub fn replay(&self, b: &mut TextBuffer, forward: bool) -> Result<ChangeSet> {
        let mut edits = Vec::with_capacity(self.0.len());
        let (mut old_end, mut new_end) = (0, 0);
        for p in &self.0 {
            let (at, to, remove, add) = if forward {
                (p.old, p.new, &p.removed, &p.inserted)
            } else {
                (p.new, p.old, &p.inserted, &p.removed)
            };
            if at > MAX_BYTES
                || to > MAX_BYTES
                || at < old_end
                || to < new_end
                || at - old_end != to - new_end
            {
                return Err(Fault::Corrupt);
            }
            old_end = at.checked_add(remove.len()).ok_or(Fault::Limit)?;
            new_end = to.checked_add(add.len()).ok_or(Fault::Limit)?;
            let range = Byte(at)..Byte(old_end);
            if !b
                .view()
                .slice(range.clone())?
                .chunks()
                .flat_map(str::bytes)
                .eq(remove.bytes())
            {
                return Err(Fault::Corrupt);
            }
            edits.push(Edit { range, text: add });
        }
        let delta = b.apply_edits(b.version(), &edits)?;
        if delta.before() == delta.after() {
            return Err(Fault::Corrupt);
        }
        Ok(delta)
    }
}
