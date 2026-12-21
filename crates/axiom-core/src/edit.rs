use crate::{Byte, Error, Line, MAX_BYTES, MAX_EDITS, Snapshot, TextSlice, Version};
use ropey::{Rope, RopeBuilder};
use std::{
    io::{ErrorKind, Read},
    ops::Range,
};

/// An edit in original snapshot byte coordinates. Contents are borrowed during apply only.
#[derive(Clone, PartialEq, Eq)]
pub struct Edit<'a> {
    /// Span to remove. An empty span inserts.
    pub range: Range<Byte>,
    /// Valid UTF-8 to insert. Empty for deletion.
    pub text: &'a str,
}

/// Mapping policy for edits at or containing the anchor and newly formed CRLF.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Affinity {
    /// Before the replacement or terminator.
    Left,
    /// After the replacement or terminator.
    Right,
}

/// One effective replacement. Byte lengths are the widths of the two spans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// Deleted bytes in the base snapshot.
    pub old: Range<Byte>,
    /// Inserted bytes in the result. A newly formed CRLF may straddle an endpoint.
    pub new: Range<Byte>,
    /// Touched base lines, including both endpoint lines, exclusive upper bound.
    pub old_lines: Range<Line>,
    /// Touched resulting lines, exclusive upper bound.
    pub new_lines: Range<Line>,
}

/// Compact ordered deltas. No retained document roots or user strings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeSet {
    before: Version,
    after: Version,
    changes: Vec<Change>,
}
impl ChangeSet {
    /// Required input stamp.
    pub fn before(&self) -> Version {
        self.before
    }
    /// Published stamp, unchanged for no-op.
    pub fn after(&self) -> Version {
        self.after
    }
    /// Ascending by original range.
    pub fn changes(&self) -> &[Change] {
        &self.changes
    }
    /// Read exact insertion bytes, even when an endpoint now falls inside CRLF.
    pub fn inserted<'a>(
        &self,
        after: &'a Snapshot,
        index: usize,
    ) -> Result<Option<TextSlice<'a>>, Error> {
        after.require(self.after)?;
        Ok(self
            .changes
            .get(index)
            .map(|c| TextSlice(after.text.byte_slice(c.new.start.0..c.new.end.0))))
    }
    /// Map a valid old byte position through this batch in O(log k + log n).
    /// At an edit start or inside, bias chooses its replacement edge. An exclusive
    /// end follows the replacement unless also the start of another edit.
    pub fn map(
        &self,
        before: &Snapshot,
        after: &Snapshot,
        at: Byte,
        bias: Affinity,
    ) -> Result<Byte, Error> {
        before.require(self.before)?;
        after.require(self.after)?;
        before.check(at)?;
        let index = self.changes.partition_point(|c| c.old.start <= at);
        let Some(c) = self.changes[..index].last() else {
            return Ok(at);
        };
        let b = if at == c.old.start || at < c.old.end {
            match bias {
                Affinity::Left => c.new.start,
                Affinity::Right => c.new.end,
            }
        } else {
            Byte(
                c.new
                    .end
                    .0
                    .checked_add(at.0 - c.old.end.0)
                    .ok_or(Error::Overflow)?,
            )
        };
        match after.check(b) {
            Err(Error::SplitCrLf(_)) => Ok(Byte(match bias {
                Affinity::Left => b.0 - 1,
                Affinity::Right => b.0 + 1,
            })),
            result => result.map(|()| b),
        }
    }
}
impl Snapshot {
    pub(crate) fn require(&self, expected: Version) -> Result<(), Error> {
        if expected != self.version {
            return Err(Error::Stale(expected, self.version));
        }
        Ok(())
    }
    fn touched(&self, r: &Range<Byte>) -> Range<Line> {
        Line(self.text.byte_to_line(r.start.0))..Line(self.text.byte_to_line(r.end.0) + 1)
    }
}

/// Exclusive mutable owner. Share snapshots with readers, never a mutable root.
pub struct TextBuffer(Snapshot);
impl TextBuffer {
    // Trial versions must never escape a failed document publication.
    pub(crate) fn stage(&self) -> Self {
        Self(self.snapshot())
    }
    pub(crate) fn from_root(root: &Snapshot) -> Self {
        Self(root.clone())
    }
    /// Create a one-line empty buffer, failing only on identity exhaustion.
    pub fn new() -> Result<Self, Error> {
        Self::from_text("")
    }
    fn create(text: Rope) -> Result<Self, Error> {
        Ok(Self(Snapshot {
            text,
            version: Version::initial()?,
        }))
    }
    /// O(n) construction preserving every scalar, including U+FEFF and NUL.
    pub fn from_text(s: &str) -> Result<Self, Error> {
        if s.len() > MAX_BYTES {
            return Err(Error::Limit);
        }
        Self::create(Rope::from_str(s))
    }
    /// Decode strictly. File adapters should first detach any transport BOM.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() > MAX_BYTES {
            return Err(Error::Limit);
        }
        Self::from_text(
            std::str::from_utf8(bytes).map_err(|e| Error::InvalidUtf8(e.valid_up_to()))?,
        )
    }
    /// Stream strict UTF-8 with bounded scratch. Retry Interrupted. No partial
    /// buffer escapes on error. Caller controls the underlying reader deadline.
    pub fn from_reader(mut input: impl Read) -> Result<Self, Error> {
        let mut builder = RopeBuilder::new();
        let mut buf = [0u8; 8192];
        let (mut total, mut carry) = (0usize, 0usize);
        loop {
            let read = match input.read(&mut buf[carry..]) {
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) => return Err(Error::Read(e.kind())),
                Ok(0) if carry > 0 => return Err(Error::InvalidUtf8(total)),
                Ok(0) => break,
                Ok(n) if n <= buf.len() - carry => n,
                Ok(_) => return Err(Error::Read(ErrorKind::InvalidData)),
            };
            let len = carry + read;
            if total + len > MAX_BYTES {
                return Err(Error::Limit);
            }
            let valid = match std::str::from_utf8(&buf[..len]) {
                Ok(s) => s,
                Err(e) if e.error_len().is_some() => {
                    return Err(Error::InvalidUtf8(total + e.valid_up_to()));
                }
                Err(e) => {
                    std::str::from_utf8(&buf[..e.valid_up_to()]).map_err(|_| Error::Invariant)?
                }
            };
            let used = valid.len();
            builder.append(valid);
            total += used;
            buf.copy_within(used..len, 0);
            carry = len - used;
        }
        Self::create(builder.finish())
    }
    /// Current immutable view, valid until the next mutable borrow.
    pub fn view(&self) -> &Snapshot {
        &self.0
    }
    /// Cheap shared root. Subsequent edits never affect it.
    pub fn snapshot(&self) -> Snapshot {
        self.0.clone()
    }
    /// Current buffer ID and revision.
    pub fn version(&self) -> Version {
        self.0.version
    }
    /// Insert at a valid byte position on the expected version.
    pub fn insert(&mut self, v: Version, b: Byte, text: &str) -> Result<ChangeSet, Error> {
        self.replace(v, b..b, text)
    }
    /// Append without changing line endings.
    pub fn append(&mut self, v: Version, text: &str) -> Result<ChangeSet, Error> {
        self.insert(v, self.0.end(), text)
    }
    /// Remove a checked range on the expected revision.
    pub fn delete(&mut self, v: Version, r: Range<Byte>) -> Result<ChangeSet, Error> {
        self.replace(v, r, "")
    }
    /// Replace a checked span. Equal bytes do not advance the revision.
    pub fn replace(
        &mut self,
        v: Version,
        range: Range<Byte>,
        text: &str,
    ) -> Result<ChangeSet, Error> {
        self.apply_edits(v, &[Edit { range, text }])
    }
    /// Validate all operations against one original state and publish once.
    /// Empty insertions are ignored after validation. Other overlaps, including
    /// identical replacements and shared starts, fail. Adjacent spans are legal.
    /// Bounds apply to input count, inserted bytes and final document separately.
    /// Returned errors leave identity, version and text unchanged.
    pub fn apply_edits(&mut self, v: Version, edits: &[Edit<'_>]) -> Result<ChangeSet, Error> {
        self.0.require(v)?;
        if edits.len() > MAX_EDITS {
            return Err(Error::Limit);
        }
        let mut ordered = Vec::with_capacity(edits.len());
        let mut inserted = 0usize;
        for e in edits {
            self.0.validate(&e.range)?;
            inserted = inserted.checked_add(e.text.len()).ok_or(Error::Overflow)?;
            if inserted > MAX_BYTES {
                return Err(Error::Limit);
            }
            if !e.range.is_empty() || !e.text.is_empty() {
                ordered.push(e);
            }
        }
        ordered.sort_unstable_by_key(|e| e.range.start);
        for pair in ordered.windows(2) {
            let (a, b) = (&pair[0].range, &pair[1].range);
            if a.start == b.start || a.end > b.start {
                return Err(Error::Overlap(b.start));
            }
        }
        // Even identical replacements participate in overlap validation. Once
        // validated, exclude them from both delta generation and tree mutation.
        ordered.retain(|e| {
            let range = e.range.start.0..e.range.end.0;
            range.len() != e.text.len() || self.0.text.byte_slice(range) != e.text
        });
        let mut out = ChangeSet {
            before: v,
            after: v,
            changes: Vec::with_capacity(ordered.len()),
        };
        let mut old_end = 0;
        let mut new_end = 0;
        let mut shifts = false;
        for e in &ordered {
            let old = e.range.clone();
            let removed = old.end.0 - old.start.0;
            shifts |= removed != e.text.len();
            let start = new_end + (old.start.0 - old_end);
            new_end = start + e.text.len();
            old_end = old.end.0;
            out.changes.push(Change {
                old_lines: self.0.touched(&old),
                old,
                new: Byte(start)..Byte(new_end),
                new_lines: Line(0)..Line(0),
            });
        }
        let size = new_end + (self.0.len_bytes() - old_end);
        if size > MAX_BYTES {
            return Err(Error::Limit);
        }
        if out.changes.is_empty() {
            return Ok(out);
        }
        let mut candidate = self.snapshot();
        for e in ordered.into_iter().rev() {
            let start = candidate.text.byte_to_char(e.range.start.0);
            let end = candidate.text.byte_to_char(e.range.end.0);
            if start != end {
                candidate.text.remove(start..end)
            }
            if !e.text.is_empty() {
                candidate.text.insert(start, e.text)
            }
        }
        // Opposite length deltas can cancel even across unchanged text.
        if shifts && size == self.0.len_bytes() && candidate.text == self.0.text {
            out.changes = Vec::new();
            return Ok(out);
        }
        for c in &mut out.changes {
            c.new_lines = candidate.touched(&c.new);
        }
        candidate.version.revision = v.revision.checked_add(1).ok_or(Error::Overflow)?;
        out.after = candidate.version;
        self.0 = candidate;
        Ok(out)
    }

    // Stage on a private shared root. Only the owner can publish, after the
    // dependent view transition has also succeeded. Never expose a trial root.
    pub(crate) fn apply_with_view<T>(
        &mut self,
        v: Version,
        edits: &[Edit<'_>],
        project: impl FnOnce(&Snapshot, &ChangeSet) -> Result<T, Error>,
    ) -> Result<(ChangeSet, T), Error> {
        let mut staged = Self(self.snapshot());
        let changes = staged.apply_edits(v, edits)?;
        let view = project(staged.view(), &changes)?;
        *self = staged;
        Ok((changes, view))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_view_projection_discards_the_staged_root() -> Result<(), Error> {
        let mut b = TextBuffer::from_text("x")?;
        let v = b.version();
        let result = b.apply_with_view(
            v,
            &[Edit {
                range: Byte(0)..Byte(1),
                text: "y",
            }],
            |trial, _| {
                assert_eq!(trial.version().revision(), 1);
                Err::<(), _>(Error::Invariant)
            },
        );
        assert_eq!(result, Err(Error::Invariant));
        assert_eq!(b.version(), v);
        assert_eq!(b.view().chunks().collect::<String>(), "x");
        Ok(())
    }

    #[test]
    fn exhausted_revision_is_atomic() -> Result<(), Error> {
        let mut b = TextBuffer::from_text("x")?;
        b.0.version.revision = u64::MAX;
        let v = b.version();
        assert_eq!(b.replace(v, Byte(0)..Byte(1), "x")?.after(), v);
        assert_eq!(b.append(v, "!"), Err(Error::Overflow));
        assert_eq!(b.version(), v);
        assert_eq!(b.view().len_bytes(), 1);
        Ok(())
    }
}
