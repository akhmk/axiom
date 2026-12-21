use super::{Direction, Selection, SelectionSet, WordPolicy, navigate, snap};
use crate::{Affinity, Byte, ChangeSet, Edit, Error, MAX_BYTES, Snapshot, TextBuffer, Version};

/// Payloads are borrowed until execution. Nonempty selections take precedence
/// over directional deletion. Empty directional edits stop at document edges.
#[derive(Clone, Copy)]
pub enum Action<'a> {
    /// Replace every selection, inserting at carets.
    Replace(&'a str),
    /// Supply one replacement per entry in normalized document order.
    Each(&'a [&'a str]),
    /// Delete only selected ranges.
    Delete,
    /// Delete a selection or one adjacent extended grapheme.
    Erase(Direction),
    /// Delete a selection or the adjacent part of a token.
    EraseWord(Direction, WordPolicy<'a>),
}

/// A validated, single-view proposal. Holds metadata and borrowed payloads,
/// never a document root. No Debug implementation to avoid printing source.
pub struct EditingPlan<'a> {
    original: SelectionSet,
    edits: Vec<Edit<'a>>,
    // One post-edit byte per original identity, including coalesced deletions.
    targets: Vec<Byte>,
}

impl SelectionSet {
    /// Plan against exactly this view and snapshot. O(k log k) plus navigation
    /// and boundary checks. No text changes until EditingPlan::apply succeeds.
    pub fn plan<'a>(&self, s: &Snapshot, action: Action<'a>) -> Result<EditingPlan<'a>, Error> {
        s.require(self.version)?;
        let count = self.entries.len();
        if let Action::Each(payloads) = action {
            if payloads.len() != count {
                return Err(Error::InvalidSelection);
            }
        }
        if let Action::EraseWord(_, policy) = action {
            policy.check()?;
        }
        let mut fuel = navigate::MAX_STEPS;
        let mut requests = Vec::with_capacity(count);
        let mut inserted = 0usize;
        for (i, c) in self.entries.iter().enumerate() {
            let mut range = c.selection.range();
            let text = match action {
                Action::Replace(text) => text,
                Action::Each(values) => values[i],
                Action::Delete => "",
                Action::Erase(dir) | Action::EraseWord(dir, _) => {
                    if range.is_empty() {
                        let at = range.start;
                        let dest = match action {
                            Action::EraseWord(_, policy) => policy.seek(s, at, dir, &mut fuel)?,
                            _ => navigate::step(s, at, dir)?,
                        };
                        range = at.min(dest)..at.max(dest);
                    }
                    ""
                }
            };
            inserted = inserted.checked_add(text.len()).ok_or(Error::Overflow)?;
            if inserted > MAX_BYTES {
                return Err(Error::Limit);
            }
            requests.push((i, Edit { range, text }));
        }
        requests.sort_unstable_by_key(|(i, e)| (e.range.start, e.range.end, *i));
        let mut edits: Vec<Edit<'a>> = Vec::with_capacity(count);
        let mut targets = vec![Byte(0); count];
        let (mut old, mut new) = (0, 0);
        for (i, edit) in requests {
            let (a, b) = (edit.range.start.0, edit.range.end.0);
            if a < old {
                let last = edits.last_mut().ok_or(Error::Invariant)?;
                if !edit.text.is_empty() || !last.text.is_empty() {
                    return Err(Error::Overlap(Byte(a)));
                }
                old = old.max(b);
                last.range.end = Byte(old);
            } else {
                // Use each edit's own result end. Mapping the shared old edge
                // right would cross an adjacent replacement or insertion.
                new += a - old + edit.text.len();
                old = b;
                if a != b || !edit.text.is_empty() {
                    edits.push(edit);
                }
            }
            targets[i] = Byte(new);
        }
        if new + (s.len_bytes() - old) > MAX_BYTES {
            return Err(Error::Limit);
        }
        Ok(EditingPlan {
            original: self.clone(),
            edits,
            targets,
        })
    }
}

impl<'a> EditingPlan<'a> {
    /// Required buffer identity and revision.
    pub fn version(&self) -> Version {
        self.original.version
    }

    /// Borrow the proposed base-coordinate batch for review.
    pub fn edits(&self) -> &[Edit<'a>] {
        &self.edits
    }

    /// Identities and selection state captured at planning time.
    pub fn before(&self) -> &SelectionSet {
        &self.original
    }

    /// Reject changed text, selections, primary, affinity, or preferred columns.
    pub fn validate(&self, s: &Snapshot, view: &SelectionSet) -> Result<(), Error> {
        s.require(self.version())?;
        if *view != self.original {
            return Err(Error::StaleSelection);
        }
        Ok(())
    }

    /// Stage through the buffer, collapse each selection to its own result end,
    /// then normalize. No partial publication on any returned error.
    pub fn apply(
        self,
        buffer: &mut TextBuffer,
        view: &mut SelectionSet,
    ) -> Result<ChangeSet, Error> {
        self.validate(buffer.view(), view)?;
        let mut next = self.original;
        let (changes, ready) = buffer.apply_with_view(next.version, &self.edits, |s, _| {
            next.version = s.version();
            for (c, at) in next.entries.iter_mut().zip(self.targets) {
                c.selection = Selection::caret(snap(s, at, Affinity::Right)?);
                c.preferred = None;
            }
            next.normalize();
            Ok(next)
        })?;
        *view = ready;
        Ok(changes)
    }
}
