use crate::{Byte, Error, Line, Position, Scalar, Utf16, Version};
use ropey::{Rope, RopeSlice};
use std::ops::Range;
use unicode_segmentation::{GraphemeCursor, GraphemeIncomplete};

/// Borrowed contiguous or fragmented text, valid for the lifetime of its snapshot.
#[derive(Clone, Copy)]
pub struct TextSlice<'a>(pub(crate) RopeSlice<'a>);
impl<'a> TextSlice<'a> {
    /// Number of UTF-8 bytes.
    pub fn len_bytes(self) -> usize {
        self.0.len_bytes()
    }
    /// Borrow UTF-8 chunks in document order, without joining them.
    pub fn chunks(self) -> impl Iterator<Item = &'a str> {
        self.0.chunks()
    }
}
impl std::fmt::Display for TextSlice<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for chunk in self.0.chunks() {
            f.write_str(chunk)?;
        }
        Ok(())
    }
}

/// Immutable root. A clone shares storage until an edit copies affected paths.
/// Send + Sync. Holding old revisions pins their reachable nodes.
#[derive(Clone)]
pub struct Snapshot {
    pub(crate) text: Rope,
    pub(crate) version: Version,
}

/// A grapheme boundary verified for one particular revision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Boundary(Version, Byte);
impl Boundary {
    /// Owning snapshot stamp.
    pub fn version(self) -> Version {
        self.0
    }
    /// Checked UTF-8 offset.
    pub fn byte(self) -> Byte {
        self.1
    }
}

impl Snapshot {
    /// Exact content equality across versions, with no flattened allocation.
    pub fn same_text(&self, other: &Self) -> bool {
        self.version == other.version || self.text == other.text
    }
    /// Identity and revision.
    pub fn version(&self) -> Version {
        self.version
    }
    /// Total UTF-8 bytes, including line terminators.
    pub fn len_bytes(&self) -> usize {
        self.text.len_bytes()
    }
    /// True for a zero-byte document.
    pub fn is_empty(&self) -> bool {
        self.len_bytes() == 0
    }
    /// Valid one-past-last position.
    pub fn end(&self) -> Byte {
        Byte(self.len_bytes())
    }
    /// One plus LF count, including an empty final line.
    pub fn line_count(&self) -> usize {
        self.text.len_lines()
    }
    /// Storage capacity estimate for diagnostics. Traverses leaves, excludes internal nodes.
    pub fn leaf_capacity(&self) -> usize {
        self.text.capacity()
    }
    /// Borrow storage chunks. A grapheme can span multiple chunks.
    pub fn chunks(&self) -> impl Iterator<Item = &str> {
        self.text.chunks()
    }
    /// Stream lines including any original terminator and the final empty line.
    pub fn lines(&self) -> impl Iterator<Item = TextSlice<'_>> {
        self.text.lines().map(TextSlice)
    }
    /// One logical line, optionally including its original terminator.
    pub fn line(&self, index: Line, include_ending: bool) -> Result<TextSlice<'_>, Error> {
        let raw = self
            .text
            .get_line(index.0)
            .ok_or(Error::InvalidLine(index))?;
        let mut n = raw.len_bytes();
        if !include_ending && n > 0 && raw.byte(n - 1) == b'\n' {
            n -= 1;
            if n > 0 && raw.byte(n - 1) == b'\r' {
                n -= 1;
            }
        }
        Ok(TextSlice(raw.byte_slice(..n)))
    }
    /// Starting byte of an existing logical line.
    pub fn line_start(&self, index: Line) -> Result<Byte, Error> {
        if index.0 >= self.line_count() {
            return Err(Error::InvalidLine(index));
        }
        Ok(Byte(self.text.line_to_byte(index.0)))
    }
    /// Half-open range on this snapshot. Both ends must be valid edit positions.
    pub fn slice(&self, range: Range<Byte>) -> Result<TextSlice<'_>, Error> {
        self.validate(&range)?;
        Ok(TextSlice(self.text.byte_slice(range.start.0..range.end.0)))
    }
    pub(crate) fn validate(&self, r: &Range<Byte>) -> Result<(), Error> {
        if r.start > r.end {
            return Err(Error::Reversed(r.start, r.end));
        }
        self.check(r.start)?;
        if r.start != r.end {
            self.check(r.end)?;
        }
        Ok(())
    }
    /// Check a byte position including EOF, rejecting CRLF interiors.
    pub fn check(&self, b: Byte) -> Result<(), Error> {
        if b > self.end() {
            return Err(Error::ByteOutOfBounds(b));
        }
        if b.0 == 0 || b == self.end() {
            return Ok(());
        }
        match self.text.byte(b.0) {
            0x80..=0xbf => Err(Error::SplitScalar(b)),
            b'\n' if self.text.byte(b.0 - 1) == b'\r' => Err(Error::SplitCrLf(b)),
            _ => Ok(()),
        }
    }
    /// Checked global byte to scalar conversion, O(log n).
    pub fn scalar(&self, b: Byte) -> Result<Scalar, Error> {
        self.check(b)?;
        Ok(Scalar(self.text.byte_to_char(b.0)))
    }
    /// Checked global scalar to byte conversion, O(log n).
    pub fn from_scalar(&self, s: Scalar) -> Result<Byte, Error> {
        if s.0 > self.text.len_chars() {
            return Err(Error::InvalidScalar(s));
        }
        let b = Byte(self.text.char_to_byte(s.0));
        self.check(b)?;
        Ok(b)
    }
    /// Checked global byte to UTF-16 conversion, O(log n).
    pub fn utf16(&self, b: Byte) -> Result<Utf16, Error> {
        Ok(Utf16(self.text.char_to_utf16_cu(self.scalar(b)?.0)))
    }
    /// Checked global UTF-16 to byte conversion. Never rounds a surrogate interior.
    pub fn from_utf16(&self, u: Utf16) -> Result<Byte, Error> {
        if u.0 > self.text.len_utf16_cu() {
            return Err(Error::InvalidUtf16(u));
        }
        let c = self.text.utf16_cu_to_char(u.0);
        if self.text.char_to_utf16_cu(c) != u.0 {
            return Err(Error::SplitSurrogate(u));
        }
        self.from_scalar(Scalar(c))
    }
    /// Line and UTF-8 column, including the content-end position.
    pub fn position(&self, b: Byte) -> Result<Position<Byte>, Error> {
        self.check(b)?;
        Ok(self.raw_position(b))
    }
    // Raw delta endpoints can be inside a newly formed CRLF.
    pub(crate) fn raw_position(&self, b: Byte) -> Position<Byte> {
        let row = self.text.byte_to_line(b.0);
        Position {
            line: Line(row),
            column: Byte(b.0 - self.text.line_to_byte(row)),
        }
    }
    fn within(&self, line: Line, b: Byte) -> Result<Byte, Error> {
        // An LF belongs to its preceding row. CRLF interiors fail check().
        self.check(b)?;
        if self.text.byte_to_line(b.0) != line.0 {
            return Err(Error::InvalidColumn(line));
        }
        Ok(b)
    }
    /// Convert line and byte column without crossing a terminator.
    pub fn from_position(&self, p: Position<Byte>) -> Result<Byte, Error> {
        let start = self.line_start(p.line)?;
        self.within(
            p.line,
            Byte(start.0.checked_add(p.column.0).ok_or(Error::Overflow)?),
        )
    }
    fn line_utf16_start(&self, line: Line) -> Result<usize, Error> {
        if line.0 >= self.line_count() {
            return Err(Error::InvalidLine(line));
        }
        Ok(self.text.char_to_utf16_cu(self.text.line_to_char(line.0)))
    }
    /// Convert to a logical UTF-16 position for protocol adapters.
    pub fn utf16_position(&self, b: Byte) -> Result<Position<Utf16>, Error> {
        let units = self.utf16(b)?.0;
        let line = Line(self.text.byte_to_line(b.0));
        Ok(Position {
            line,
            column: Utf16(units - self.line_utf16_start(line)?),
        })
    }
    /// Convert a checked UTF-16 line position to bytes.
    pub fn from_utf16_position(&self, p: Position<Utf16>) -> Result<Byte, Error> {
        let base = self.line_utf16_start(p.line)?;
        let u = base.checked_add(p.column.0).ok_or(Error::Overflow)?;
        self.within(p.line, self.from_utf16(Utf16(u))?)
    }
    /// Convert to a scalar column.
    pub fn scalar_position(&self, b: Byte) -> Result<Position<Scalar>, Error> {
        let line = self.position(b)?.line;
        Ok(Position {
            line,
            column: Scalar(self.scalar(b)?.0 - self.scalar(self.line_start(line)?)?.0),
        })
    }
    /// Convert a checked scalar line position to bytes.
    pub fn from_scalar_position(&self, p: Position<Scalar>) -> Result<Byte, Error> {
        let base = self.scalar(self.line_start(p.line)?)?.0;
        self.within(
            p.line,
            self.from_scalar(Scalar(base.checked_add(p.column.0).ok_or(Error::Overflow)?))?,
        )
    }

    /// Next extended grapheme boundary strictly after b, or None at EOF.
    pub fn next_grapheme(&self, b: Byte) -> Result<Option<Boundary>, Error> {
        self.grapheme(b, 1)
    }
    /// Previous extended grapheme boundary strictly before b, or None at start.
    pub fn previous_grapheme(&self, b: Byte) -> Result<Option<Boundary>, Error> {
        self.grapheme(b, -1)
    }
    /// Return a boundary token only if b lies on an extended grapheme edge.
    pub fn boundary(&self, b: Byte) -> Result<Option<Boundary>, Error> {
        self.grapheme(b, 0)
    }
    fn grapheme(&self, b: Byte, direction: i8) -> Result<Option<Boundary>, Error> {
        self.check(b)?;
        if (direction < 0 && b.0 == 0) || (direction > 0 && b == self.end()) {
            return Ok(None);
        }
        if direction == 0 && (b.0 == 0 || b == self.end()) {
            return Ok(Some(Boundary(self.version, b)));
        }
        let mut cursor = GraphemeCursor::new(b.0, self.len_bytes(), true);
        let (mut chunk, mut start, ..) =
            self.text
                .chunk_at_byte(if direction < 0 { b.0 - 1 } else { b.0 });
        loop {
            let result = match direction {
                -1 => cursor.prev_boundary(chunk, start),
                1 => cursor.next_boundary(chunk, start),
                _ => cursor.is_boundary(chunk, start).map(|ok| ok.then_some(b.0)),
            };
            match result {
                Ok(found) => return Ok(found.map(|n| Boundary(self.version, Byte(n)))),
                Err(GraphemeIncomplete::PreContext(end)) if end > 0 => {
                    let (part, base, ..) = self.text.chunk_at_byte(end - 1);
                    cursor.provide_context(&part[..end - base], base);
                }
                Err(GraphemeIncomplete::PrevChunk) if start > 0 => {
                    (chunk, start, ..) = self.text.chunk_at_byte(start - 1);
                }
                Err(GraphemeIncomplete::NextChunk) if start + chunk.len() < self.len_bytes() => {
                    (chunk, start, ..) = self.text.chunk_at_byte(start + chunk.len());
                }
                _ => return Err(Error::Invariant),
            }
        }
    }
}
