//! Logical interaction state for one view. Positions are half-open UTF-8 bytes
//! on one exact snapshot. Only validated sets can plan edits. Failed operations
//! leave the set unchanged. No view owns the document or retains its root.
use crate::{Affinity, Byte, ChangeSet, Error, MAX_EDITS, Scalar, Snapshot, Version};
use std::ops::Range;

mod navigate;
mod occurrence;
mod plan;
pub use navigate::{Direction, Motion, WordPolicy};
pub use occurrence::{Find, Occurrence};
pub use plan::{Action, EditingPlan};

/// Identity local to a view. Survives motion, remapping and primary merges.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct SelectionId(pub(crate) u64);

/// A proposed grapheme edge and its insertion and seam bias.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Endpoint {
    /// Absolute byte offset, EOF allowed.
    pub byte: Byte,
    /// How external edits at this offset attach.
    pub affinity: Affinity,
}

/// Oriented request. Validate against the originating snapshot on admission.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Selection {
    /// Fixed while extending.
    pub anchor: Endpoint,
    /// Moving endpoint.
    pub head: Endpoint,
}

/// Endpoint to retain when collapsing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Collapse {
    /// Original anchor.
    Anchor,
    /// Active endpoint.
    Head,
    /// Smaller byte offset.
    Start,
    /// Larger byte offset.
    End,
}

impl Selection {
    /// Right-biased caret.
    pub fn caret(at: Byte) -> Self {
        Self::new(at, at)
    }

    /// Outward biases for a range, right bias for a caret.
    pub fn new(anchor: Byte, head: Byte) -> Self {
        let endpoint = |a, b| Endpoint {
            byte: a,
            affinity: if a < b {
                Affinity::Left
            } else {
                Affinity::Right
            },
        };
        Self {
            anchor: endpoint(anchor, head),
            head: endpoint(head, anchor),
        }
    }

    /// Normalized half-open byte span, without changing direction.
    pub fn range(self) -> Range<Byte> {
        self.anchor.byte.min(self.head.byte)..self.anchor.byte.max(self.head.byte)
    }
    /// True when the active endpoint precedes the anchor.
    pub fn backward(self) -> bool {
        self.head.byte < self.anchor.byte
    }

    /// Swap both endpoints, including their biases.
    pub fn reversed(self) -> Self {
        Self {
            anchor: self.head,
            head: self.anchor,
        }
    }

    /// Keep the chosen endpoint and its bias.
    pub fn collapsed(self, which: Collapse) -> Self {
        let head = match which {
            Collapse::Anchor => self.anchor,
            Collapse::Head => self.head,
            Collapse::Start if self.backward() => self.head,
            Collapse::End if !self.backward() => self.head,
            _ => self.anchor,
        };
        Self { anchor: head, head }
    }

    fn check(self, s: &Snapshot) -> Result<(), Error> {
        edge(s, self.anchor.byte)?;
        if self.head.byte != self.anchor.byte {
            edge(s, self.head.byte)?;
        }
        Ok(())
    }
}

fn edge(s: &Snapshot, at: Byte) -> Result<(), Error> {
    s.boundary(at)?.ok_or(Error::SplitGrapheme(at))?;
    Ok(())
}

// Only projections may round, never an externally supplied endpoint.
fn snap(s: &Snapshot, at: Byte, bias: Affinity) -> Result<Byte, Error> {
    let at = match s.check(at) {
        Err(Error::SplitCrLf(_)) => match bias {
            Affinity::Left => Byte(at.0 - 1),
            Affinity::Right => Byte(at.0 + 1),
        },
        other => {
            other?;
            at
        }
    };
    if s.boundary(at)?.is_some() {
        return Ok(at);
    }
    match bias {
        Affinity::Left => s.previous_grapheme(at)?,
        Affinity::Right => s.next_grapheme(at)?,
    }
    .map(|b| b.byte())
    .ok_or(Error::Invariant)
}

/// One entry in a set. A caret is an empty selection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Cursor {
    /// Stable within this view until removed, merged away or replaced.
    pub id: SelectionId,
    /// Checked endpoints on the set's version.
    pub selection: Selection,
    /// Desired logical scalar column during consecutive vertical moves.
    pub preferred: Option<Scalar>,
}

/// Nonempty document-ordered collection. Clone to create an independent view.
/// Storage is O(k) for k entries. No source text is copied.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SelectionSet {
    version: Version,
    entries: Vec<Cursor>,
    primary: usize,
    next: u64,
    limit: usize,
}

impl SelectionSet {
    pub(crate) fn watermark(&self) -> u64 {
        self.next
    }
    // Decode only into a private history candidate. Check every endpoint
    // against its corresponding replayed snapshot before exposing a view.
    pub(crate) fn recorded(
        version: Version,
        entries: Vec<Cursor>,
        primary: usize,
        next: u64,
        limit: usize,
    ) -> Result<Self, Error> {
        if primary >= entries.len() || entries.len() > limit || limit > MAX_EDITS {
            return Err(Error::InvalidSelection);
        }
        let mut ids = std::collections::BTreeSet::new();
        for c in &entries {
            if c.id.0 == 0
                || c.id.0 > next
                || !ids.insert(c.id)
                || c.preferred.is_some_and(|p| p.0 > crate::MAX_BYTES)
            {
                return Err(Error::InvalidSelection);
            }
        }
        let v = Self {
            version,
            entries,
            primary,
            next,
            limit,
        };
        let mut check = v.clone();
        check.normalize();
        if check != v {
            return Err(Error::InvalidSelection);
        }
        Ok(v)
    }
    pub(crate) fn restore(&self, s: &Snapshot, live: &Self) -> Result<Self, Error> {
        if self.entries.len() > live.limit {
            return Err(Error::Limit);
        }
        for c in &self.entries {
            c.selection.check(s)?
        }
        Ok(Self {
            version: s.version(),
            next: live.next.max(self.next),
            limit: live.limit,
            ..self.clone()
        })
    }
    /// Start a view at a checked edge. Limit is the buffer batch limit.
    pub fn new(s: &Snapshot, at: Byte) -> Result<Self, Error> {
        Self::from_selections(s, &[Selection::caret(at)], 0, MAX_EDITS)
    }

    /// Validate all requests before sorting. Primary names an input index.
    /// Limits apply before merging and cannot exceed MAX_EDITS.
    pub fn from_selections(
        s: &Snapshot,
        input: &[Selection],
        primary: usize,
        limit: usize,
    ) -> Result<Self, Error> {
        if !(1..=MAX_EDITS).contains(&limit) {
            return Err(Error::Limit);
        }
        let mut set = Self {
            version: s.version(),
            entries: Vec::new(),
            primary: 0,
            next: 0,
            limit,
        };
        set.replace(s, input, primary)?;
        Ok(set)
    }

    /// Replace from stamped provider ranges. All entries receive fresh IDs.
    pub fn replace(
        &mut self,
        s: &Snapshot,
        input: &[Selection],
        primary: usize,
    ) -> Result<(), Error> {
        s.require(self.version)?;
        if input.len() > self.limit {
            return Err(Error::Limit);
        }
        if primary >= input.len() {
            return Err(Error::InvalidSelection);
        }
        let mut next = Self {
            entries: Vec::with_capacity(input.len()),
            primary,
            ..*self
        };
        for &sel in input {
            sel.check(s)?;
            next.push(sel)?;
        }
        next.normalize();
        *self = next;
        Ok(())
    }

    fn push(&mut self, selection: Selection) -> Result<(), Error> {
        if self.entries.len() >= self.limit {
            return Err(Error::Limit);
        }
        self.next = self.next.checked_add(1).ok_or(Error::Overflow)?;
        self.entries.push(Cursor {
            id: SelectionId(self.next),
            selection,
            preferred: None,
        });
        Ok(())
    }

    /// Buffer identity and revision shared by every entry.
    pub fn version(&self) -> Version {
        self.version
    }
    /// Borrow the canonical order. Independent replacement payloads use this order.
    pub fn cursors(&self) -> &[Cursor] {
        &self.entries
    }
    /// Current primary. Its identity wins a merge.
    pub fn primary(&self) -> Cursor {
        self.entries[self.primary]
    }
    /// Maximum requests in one operation.
    pub fn limit(&self) -> usize {
        self.limit
    }

    /// Add a request and normalize, retaining the current primary.
    pub fn add(&mut self, s: &Snapshot, selection: Selection) -> Result<(), Error> {
        s.require(self.version)?;
        selection.check(s)?;
        self.push(selection)?;
        self.normalize();
        Ok(())
    }

    fn index(&self, id: SelectionId) -> Result<usize, Error> {
        self.entries
            .iter()
            .position(|c| c.id == id)
            .ok_or(Error::InvalidSelection)
    }

    /// Choose a surviving identity without moving it.
    pub fn set_primary(&mut self, id: SelectionId) -> Result<(), Error> {
        self.primary = self.index(id)?;
        Ok(())
    }

    /// Reject removal of the last entry. Prefer the next neighbor on primary removal.
    pub fn remove(&mut self, id: SelectionId) -> Result<(), Error> {
        if self.entries.len() == 1 {
            return Err(Error::InvalidSelection);
        }
        let i = self.index(id)?;
        self.entries.remove(i);
        if i < self.primary || self.primary == self.entries.len() {
            self.primary -= 1;
        }
        Ok(())
    }

    /// Remove the newest surviving entry, including a recently added occurrence.
    pub fn remove_latest(&mut self) -> Result<(), Error> {
        let id = self
            .entries
            .iter()
            .map(|c| c.id)
            .max()
            .ok_or(Error::InvalidSelection)?;
        self.remove(id)
    }

    /// Keep only the primary entry.
    pub fn clear_secondary(&mut self) {
        let primary = self.primary();
        self.entries.clear();
        self.entries.push(primary);
        self.primary = 0;
    }

    /// O(k log k) worst case. Adjacent ranges stay separate. A caret belongs
    /// to a range at its start or interior, never at its exclusive end.
    pub fn normalize(&mut self) {
        let primary = self.primary().id;
        self.entries.sort_unstable_by_key(|c| {
            let r = c.selection.range();
            (r.start, r.end, c.id)
        });
        let mut last = 0;
        self.primary = 0;
        for i in 1..self.entries.len() {
            let cur = self.entries[i];
            let prev = &mut self.entries[last];
            let a = prev.selection.range();
            let b = cur.selection.range();
            if b.start == a.start || b.start < a.end {
                if cur.id == primary {
                    *prev = cur;
                }
                let end = a.end.max(b.end);
                if prev.selection.range() != (a.start..end) {
                    prev.selection = if prev.selection.backward() {
                        Selection::new(end, a.start)
                    } else {
                        Selection::new(a.start, end)
                    };
                    prev.preferred = None;
                }
            } else {
                last += 1;
                self.entries[last] = cur;
            }
            if cur.id == primary {
                self.primary = last;
            }
        }
        self.entries.truncate(last + 1);
    }

    /// Reverse every oriented selection.
    pub fn reverse(&mut self) {
        for c in &mut self.entries {
            c.selection = c.selection.reversed();
            c.preferred = None;
        }
    }

    /// Collapse each entry, then deduplicate coincident carets.
    pub fn collapse(&mut self, which: Collapse) {
        for c in &mut self.entries {
            c.selection = c.selection.collapsed(which);
            c.preferred = None;
        }
        self.normalize();
    }

    /// Select the complete document with the primary identity.
    pub fn select_all(&mut self, s: &Snapshot) -> Result<(), Error> {
        s.require(self.version)?;
        self.clear_secondary();
        self.entries[0].selection = Selection::new(Byte(0), s.end());
        self.entries[0].preferred = None;
        Ok(())
    }

    /// Follow exactly one published transition in another view. Both endpoints
    /// move independently using their own affinity, then snap out of new clusters.
    pub fn remap(
        &mut self,
        before: &Snapshot,
        after: &Snapshot,
        delta: &ChangeSet,
    ) -> Result<(), Error> {
        before.require(self.version)?;
        let mut next = self.clone();
        let map = |e: Endpoint| -> Result<Endpoint, Error> {
            let at = delta.map(before, after, e.byte, e.affinity)?;
            Ok(Endpoint {
                byte: snap(after, at, e.affinity)?,
                ..e
            })
        };
        for c in &mut next.entries {
            let anchor = map(c.selection.anchor)?;
            let head = if c.selection.head == c.selection.anchor {
                anchor
            } else {
                map(c.selection.head)?
            };
            c.selection = Selection { anchor, head };
            if before.version() != after.version() {
                c.preferred = None;
            }
        }
        next.version = after.version();
        next.normalize();
        *self = next;
        Ok(())
    }
}
