use super::{Direction, Selection, SelectionSet, WordPolicy, navigate};
use crate::{Byte, Error, Snapshot};
use std::ops::Range;

/// Literal search within one snapshot. Matching is byte-exact unless ASCII
/// folding is requested. Non-ASCII bytes always retain exact spelling.
#[derive(Clone, Copy, Default)]
pub struct Find<'a> {
    /// Ignore only ASCII case, never perform lossy Unicode folding.
    pub ascii_insensitive: bool,
    /// Require token edges according to the supplied navigation policy.
    pub whole_word: Option<WordPolicy<'a>>,
    /// Search the other side of the primary after exhausting this direction.
    pub wrap: bool,
}

/// Which literal matches to select.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Occurrence {
    /// Add the next match in this direction and make it primary.
    Add(Direction),
    /// Replace the primary with the next match, keeping its identity.
    Skip(Direction),
    /// Replace the set with all nonoverlapping matches in document order.
    All,
}

impl Find<'_> {
    // KMP streams through leaves. Reject split graphemes and CRLF at either
    // endpoint. Only accepted hits consume their full span.
    fn visit(
        self,
        s: &Snapshot,
        literal: &str,
        mut emit: impl FnMut(Range<Byte>) -> Result<bool, Error>,
    ) -> Result<(), Error> {
        if literal.is_empty() {
            return Err(Error::EmptyPattern);
        }
        if literal.len() > 1 << 20 {
            return Err(Error::Limit);
        }
        if let Some(p) = self.whole_word {
            p.check()?;
        }
        let equal = |a: u8, b: u8| {
            if self.ascii_insensitive {
                a.eq_ignore_ascii_case(&b)
            } else {
                a == b
            }
        };
        let bytes = literal.as_bytes();
        let mut failure = vec![0; bytes.len()];
        let mut n = 0;
        for i in 1..bytes.len() {
            while n > 0 && !equal(bytes[n], bytes[i]) {
                n = failure[n - 1];
            }
            if equal(bytes[n], bytes[i]) {
                n += 1;
            }
            failure[i] = n;
        }
        let mut fuel = navigate::MAX_STEPS;
        let mut matches_edge = |at| -> Result<bool, Error> {
            navigate::charge(&mut fuel)?;
            match s.boundary(at) {
                Ok(None) | Err(Error::SplitCrLf(_)) => Ok(false),
                Err(e) => Err(e),
                Ok(Some(_)) => self
                    .whole_word
                    .map_or(Ok(true), |policy| policy.separates(s, at)),
            }
        };
        n = 0;
        for (i, b) in s.chunks().flat_map(str::bytes).enumerate() {
            while n > 0 && !equal(bytes[n], b) {
                n = failure[n - 1];
            }
            if equal(bytes[n], b) {
                n += 1;
            }
            if n == bytes.len() {
                let r = Byte(i + 1 - n)..Byte(i + 1);
                if matches_edge(r.start)? && matches_edge(r.end)? {
                    if !emit(r)? {
                        break;
                    }
                    n = 0;
                } else {
                    n = failure[n - 1];
                }
            }
        }
        Ok(())
    }
}

impl SelectionSet {
    /// Select literal occurrences. Returns false on no hit, preserving the set.
    /// All searches use leftmost nonoverlapping matches. Forward starts at the
    /// primary end, backward at its start. Existing ranges exclude intersections.
    pub fn occurrences(
        &mut self,
        s: &Snapshot,
        literal: &str,
        options: Find<'_>,
        mode: Occurrence,
    ) -> Result<bool, Error> {
        s.require(self.version)?;
        let primary = self.primary().selection.range();
        let mut hits = Vec::new();
        let mut current = None;
        let mut wrapped = None;
        options.visit(s, literal, |r| {
            if mode == Occurrence::All {
                if hits.len() == self.limit {
                    return Err(Error::Limit);
                }
                hits.push(Selection::new(r.start, r.end));
                return Ok(true);
            }
            let i = self
                .entries
                .partition_point(|c| c.selection.range().end <= r.start);
            if self
                .entries
                .get(i)
                .is_some_and(|c| c.selection.range().start < r.end)
            {
                return Ok(true);
            }
            let sel = Selection::new(r.start, r.end);
            match mode {
                Occurrence::Add(Direction::Forward) | Occurrence::Skip(Direction::Forward) => {
                    if r.start >= primary.end {
                        current = Some(sel);
                        return Ok(false);
                    }
                    wrapped.get_or_insert(sel);
                }
                _ => {
                    if r.end <= primary.start {
                        current = Some(sel);
                    } else if !options.wrap {
                        return Ok(false);
                    } else {
                        wrapped = Some(sel);
                    }
                }
            }
            Ok(true)
        })?;
        if mode == Occurrence::All {
            if hits.is_empty() {
                return Ok(false);
            }
            let index = hits
                .iter()
                .position(|sel| sel.range() == primary)
                .unwrap_or(0);
            self.replace(s, &hits, index)?;
            return Ok(true);
        }
        let Some(found) = current.or(if options.wrap { wrapped } else { None }) else {
            return Ok(false);
        };
        if matches!(mode, Occurrence::Skip(_)) {
            let c = &mut self.entries[self.primary];
            c.selection = found;
            c.preferred = None;
        } else {
            self.push(found)?;
            self.primary = self.entries.len() - 1;
        }
        self.normalize();
        Ok(true)
    }
}
