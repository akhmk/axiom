use super::{Cursor, Selection, SelectionSet, edge, snap};
use crate::{Affinity, Boundary, Byte, Error, Line, Position, Scalar, Snapshot};

/// Logical order, independent of bidi layout.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Direction {
    /// Toward byte zero or the preceding line.
    Backward,
    /// Toward EOF or the following line.
    Forward,
}

/// Classify graphemes by their first scalar. No language parser is involved.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WordPolicy<'a> {
    /// Letters and numbers, joining internal straight and curved apostrophes.
    Natural,
    /// Alphanumeric runs plus specified joiners, for example "_" or "_-".
    Identifier(&'a str),
    /// Split case, acronym and digit transitions. Group specified separators.
    Subword(&'a str),
}

/// One logical motion. Counts repeat it on the same snapshot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Motion<'a> {
    /// One extended grapheme.
    Grapheme(Direction),
    /// Beginning or end of the document.
    Document(Direction),
    /// Beginning or content end of the current line.
    Line(Direction),
    /// First nonblank edge or edge after the last nonblank grapheme.
    NonBlank(Direction),
    /// Previous or next logical line, retaining a scalar column.
    Vertical(Direction),
    /// Exact logical destination. Reject columns inside a grapheme.
    To(Position<Scalar>),
    /// Previous or next token boundary, including whitespace runs.
    Word(Direction, WordPolicy<'a>),
    /// Start of the current token, preferring the right token at a seam.
    WordStart(WordPolicy<'a>),
    /// End of the current token.
    WordEnd(WordPolicy<'a>),
}

// Bound repeated steps across the entire set, including scans on long lines.
pub(super) const MAX_STEPS: usize = 1 << 20;
pub(super) fn charge(left: &mut usize) -> Result<(), Error> {
    *left = left.checked_sub(1).ok_or(Error::Limit)?;
    Ok(())
}

pub(super) fn step(s: &Snapshot, at: Byte, d: Direction) -> Result<Byte, Error> {
    let next = match d {
        Direction::Forward => s.next_grapheme(at)?,
        Direction::Backward => s.previous_grapheme(at)?,
    };
    Ok(next.map_or(at, |v| v.byte()))
}

fn first(s: &Snapshot, at: Byte) -> Result<char, Error> {
    s.text.get_char(s.scalar(at)?.0).ok_or(Error::Invariant)
}

#[derive(Eq, PartialEq)]
enum Kind {
    Word,
    Space,
    Separator,
    Punctuation,
    Symbol,
}
impl WordPolicy<'_> {
    pub(super) fn check(self) -> Result<(), Error> {
        match self {
            Self::Identifier(chars) | Self::Subword(chars) if chars.len() > 128 => {
                Err(Error::Limit)
            }
            _ => Ok(()),
        }
    }

    fn kind(self, s: &Snapshot, at: Byte, ch: char) -> Result<Kind, Error> {
        if ch.is_whitespace() {
            return Ok(Kind::Space);
        }
        match self {
            Self::Identifier(extra) if extra.contains(ch) => return Ok(Kind::Word),
            Self::Subword(seps) if seps.contains(ch) => return Ok(Kind::Separator),
            Self::Natural if matches!(ch, '\'' | '’') && at != Byte(0) => {
                let next = step(s, at, Direction::Forward)?;
                if next < s.end()
                    && first(s, next)?.is_alphanumeric()
                    && first(s, step(s, at, Direction::Backward)?)?.is_alphanumeric()
                {
                    return Ok(Kind::Word);
                }
            }
            _ => {}
        }
        Ok(if ch.is_alphanumeric() {
            Kind::Word
        } else if ch.is_ascii_punctuation() || matches!(ch, '。' | '，' | '、' | '’' | '—' | '،')
        {
            Kind::Punctuation
        } else {
            Kind::Symbol
        })
    }

    pub(super) fn separates(self, s: &Snapshot, pos: Byte) -> Result<bool, Error> {
        if pos == Byte(0) || pos == s.end() {
            return Ok(true);
        }
        let prev = step(s, pos, Direction::Backward)?;
        let (a, b) = (first(s, prev)?, first(s, pos)?);
        self.split_pair(s, prev, pos, a, b)
    }

    fn split_pair(
        self,
        s: &Snapshot,
        prev: Byte,
        pos: Byte,
        a: char,
        b: char,
    ) -> Result<bool, Error> {
        let kind = self.kind(s, prev, a)?;
        if kind != self.kind(s, pos, b)? {
            return Ok(true);
        }
        if matches!(self, Self::Subword(_)) && kind == Kind::Word {
            if a.is_numeric() != b.is_numeric() || (a.is_lowercase() && b.is_uppercase()) {
                return Ok(true);
            }
            if a.is_uppercase() && b.is_uppercase() {
                let next = step(s, pos, Direction::Forward)?;
                return Ok(next < s.end() && first(s, next)?.is_lowercase());
            }
        }
        Ok(false)
    }

    pub(super) fn seek(
        self,
        s: &Snapshot,
        mut at: Byte,
        dir: Direction,
        fuel: &mut usize,
    ) -> Result<Byte, Error> {
        self.check()?;
        loop {
            // Starting at a verified edge, two adjacent ASCII scalars always
            // have a grapheme break except CRLF. Reuse one leaf for the run.
            // At a seam or non-ASCII scalar the contextual iterator takes over.
            if dir == Direction::Forward && at < s.end() {
                let (chunk, start, ..) = s.text.chunk_at_byte(at.0);
                for pair in chunk.as_bytes()[at.0 - start..].windows(2) {
                    if !pair.is_ascii() || pair == b"\r\n" {
                        break;
                    }
                    charge(fuel)?;
                    let next = Byte(at.0 + 1);
                    if self.split_pair(s, at, next, char::from(pair[0]), char::from(pair[1]))? {
                        return Ok(next);
                    }
                    at = next;
                }
            }
            charge(fuel)?;
            at = step(s, at, dir)?;
            if self.separates(s, at)? {
                return Ok(at);
            }
        }
    }

    fn current(self, s: &Snapshot, at: Byte, fuel: &mut usize) -> Result<Selection, Error> {
        self.check()?;
        let end = if at == s.end() {
            at
        } else {
            self.seek(s, at, Direction::Forward, fuel)?
        };
        let start = self.seek(s, end, Direction::Backward, fuel)?;
        Ok(Selection::new(start, end))
    }
}

fn line_bounds(s: &Snapshot, row: Line) -> Result<(Byte, Byte), Error> {
    let start = s.line_start(row)?;
    Ok((start, Byte(start.0 + s.line(row, false)?.len_bytes())))
}

fn vertical_target(s: &Snapshot, row: Line, column: Scalar) -> Result<Byte, Error> {
    let (start, end) = line_bounds(s, row)?;
    let first = s.scalar(start)?.0;
    if column.0 >= s.scalar(end)?.0 - first {
        return Ok(end);
    }
    snap(s, s.from_scalar(Scalar(first + column.0))?, Affinity::Left)
}

impl Motion<'_> {
    fn target(
        self,
        s: &Snapshot,
        at: Byte,
        preferred: &mut Option<Scalar>,
        fuel: &mut usize,
    ) -> Result<Byte, Error> {
        use Direction::{Backward, Forward};
        if !matches!(self, Self::Vertical(_)) {
            *preferred = None;
        }
        match self {
            Self::Grapheme(d) => step(s, at, d),
            Self::Word(d, policy) => policy.seek(s, at, d, fuel),
            Self::WordStart(p) => Ok(p.current(s, at, fuel)?.anchor.byte),
            Self::WordEnd(p) => Ok(p.current(s, at, fuel)?.head.byte),
            Self::Document(Backward) => Ok(Byte(0)),
            Self::Document(Forward) => Ok(s.end()),
            Self::To(p) => {
                let dest = s.from_scalar_position(p)?;
                edge(s, dest)?;
                Ok(dest)
            }
            Self::Vertical(d) => {
                let p = s.scalar_position(at)?;
                let column = *preferred.get_or_insert(p.column);
                let row = match d {
                    Backward if p.line.0 > 0 => Line(p.line.0 - 1),
                    Forward if p.line.0 + 1 < s.line_count() => Line(p.line.0 + 1),
                    _ => return Ok(at),
                };
                vertical_target(s, row, column)
            }
            Self::Line(d) | Self::NonBlank(d) => {
                let (mut a, mut b) = line_bounds(s, s.position(at)?.line)?;
                if matches!(self, Self::NonBlank(_)) {
                    while a < b {
                        charge(fuel)?;
                        let probe = if d == Backward {
                            a
                        } else {
                            step(s, b, Backward)?
                        };
                        if !first(s, probe)?.is_whitespace() {
                            break;
                        }
                        if d == Backward {
                            a = step(s, a, Forward)?;
                        } else {
                            b = probe;
                        }
                    }
                }
                Ok(if d == Backward { a } else { b })
            }
        }
    }
}

impl Cursor {
    fn move_to(&mut self, dest: Byte, extend: bool) {
        if extend {
            self.selection.head = Selection::caret(dest).head;
        } else {
            self.selection = Selection::caret(dest);
        }
    }
}

impl SelectionSet {
    fn transform(
        &mut self,
        s: &Snapshot,
        mut f: impl FnMut(&mut Cursor) -> Result<(), Error>,
    ) -> Result<(), Error> {
        s.require(self.version)?;
        let mut next = self.clone();
        for c in &mut next.entries {
            f(c)?;
        }
        next.normalize();
        *self = next;
        Ok(())
    }

    /// Move from each head, either keeping its exact anchor or forming a caret.
    /// Edges stop movement. Zero count is invalid. Scans have a shared step cap.
    pub fn move_by(
        &mut self,
        s: &Snapshot,
        motion: Motion<'_>,
        count: usize,
        extend: bool,
    ) -> Result<(), Error> {
        if count == 0 {
            return Err(Error::InvalidMovement);
        }
        let mut fuel = MAX_STEPS;
        self.transform(s, |c| {
            let mut at = c.selection.head.byte;
            for _ in 0..count {
                charge(&mut fuel)?;
                let next = motion.target(s, at, &mut c.preferred, &mut fuel)?;
                if next == at {
                    break;
                }
                at = next;
            }
            c.move_to(at, extend);
            Ok(())
        })
    }

    /// Accept per-cursor movement from a layout or semantic adapter. Returning
    /// a boundary from another snapshot rejects the entire transition.
    pub fn move_with(
        &mut self,
        s: &Snapshot,
        extend: bool,
        mut destination: impl FnMut(Cursor) -> Result<Boundary, Error>,
    ) -> Result<(), Error> {
        self.transform(s, |c| {
            let dest = destination(*c)?;
            s.require(dest.version())?;
            c.move_to(dest.byte(), extend);
            c.preferred = None;
            Ok(())
        })
    }

    /// Select the token at each head, including whitespace and punctuation.
    pub fn select_word(&mut self, s: &Snapshot, policy: WordPolicy<'_>) -> Result<(), Error> {
        let mut fuel = MAX_STEPS;
        self.transform(s, |c| {
            c.selection = policy.current(s, c.selection.head.byte, &mut fuel)?;
            c.preferred = None;
            Ok(())
        })
    }

    /// Select each head's logical line, including the terminator when present.
    pub fn select_lines(&mut self, s: &Snapshot) -> Result<(), Error> {
        self.transform(s, |c| {
            let row = s.position(c.selection.head.byte)?.line;
            let start = s.line_start(row)?;
            let end = Byte(start.0 + s.line(row, true)?.len_bytes());
            c.selection = Selection::new(start, end);
            c.preferred = None;
            Ok(())
        })
    }

    /// Replace with per-line logical scalar spans, clipping short lines and
    /// rounding interior grapheme positions left. No virtual space or pixel units.
    pub fn columns(
        &mut self,
        s: &Snapshot,
        anchor: Position<Scalar>,
        head: Position<Scalar>,
    ) -> Result<(), Error> {
        s.require(self.version)?;
        s.line_start(anchor.line)?;
        s.line_start(head.line)?;
        let count = anchor.line.0.abs_diff(head.line.0) + 1;
        if count > self.limit {
            return Err(Error::Limit);
        }
        let first = anchor.line.0.min(head.line.0);
        let mut input = Vec::with_capacity(count);
        for i in first..first + count {
            input.push(Selection::new(
                vertical_target(s, Line(i), anchor.column)?,
                vertical_target(s, Line(i), head.column)?,
            ));
        }
        self.replace(s, &input, head.line.0 - first)
    }
}
