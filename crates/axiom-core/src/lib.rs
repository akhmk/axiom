//! Headless, immutable text revisions and checked edits.
//!
//! Offsets are zero based. Edit and slice ranges are half-open. All public
//! operations reject interior UTF-8 and CRLF offsets. A low-level edit may
//! split an extended grapheme. Interactive users should use grapheme navigation.
//!
//! ```
//! use axiom_core::{TextBuffer, Byte};
//! let mut buffer = TextBuffer::from_text("Қазақ")?;
//! let before = buffer.snapshot();
//! buffer.insert(before.version(), Byte(0), "✨")?;
//! assert_eq!(before.len_bytes(), 10);
//! # Ok::<(), axiom_core::Error>(())
//! ```
// Rust 1.85 checks dev dependencies separately for each test binary.
#[cfg(test)]
use proptest as _;
use std::sync::atomic::{AtomicU64, Ordering};
pub mod command;
pub mod cursor;
mod edit;
pub mod history;
mod snapshot;
pub use edit::{Affinity, Change, ChangeSet, Edit, TextBuffer};
pub use snapshot::{Boundary, Snapshot, TextSlice};

/// Maximum editable payload, excluding any external encoding marker.
pub const MAX_BYTES: usize = 128 * 1024 * 1024;
/// Maximum number of operations accepted in one batch.
pub const MAX_EDITS: usize = 65536;

/// Process-local incarnation identity, unrelated to a filename or durable ID.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct BufferId(u64);

/// Identifies one immutable state. Never compare revision numbers across buffers.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Version {
    id: BufferId,
    revision: u64,
}
impl Version {
    /// Stable until the buffer is discarded.
    pub fn id(self) -> BufferId {
        self.id
    }
    /// Starts at zero and increments once per effective batch.
    pub fn revision(self) -> u64 {
        self.revision
    }
    fn initial() -> Result<Self, Error> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        // fetch_update is the spelling supported by the workspace MSRV.
        #[allow(deprecated)]
        let id = NEXT
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .map_err(|_| Error::Overflow)?;
        Ok(Self {
            id: BufferId(id),
            revision: 0,
        })
    }
}

macro_rules! unit {
    ($name:ident, $doc:literal) => {
        #[doc=$doc]
        #[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub usize);
    };
}
unit!(Byte, "UTF-8 byte offset.");
unit!(Scalar, "Unicode scalar offset.");
unit!(Utf16, "UTF-16 code unit offset.");
unit!(Line, "Logical LF-delimited line index.");

/// Logical position with column units selected by the type parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position<U> {
    /// Logical line.
    pub line: Line,
    /// Zero-based column, excluding the terminator.
    pub column: U,
}

/// Recoverable failures. No variant captures user text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// Offset past EOF.
    ByteOutOfBounds(Byte),
    /// Not a scalar boundary.
    SplitScalar(Byte),
    /// Between CR and LF.
    SplitCrLf(Byte),
    /// Interactive endpoint inside an extended grapheme.
    SplitGrapheme(Byte),
    /// Missing identity, empty set, invalid primary or mismatched payload count.
    InvalidSelection,
    /// The view has changed since the edit was planned.
    StaleSelection,
    /// Invalid motion count or unsupported logical column.
    InvalidMovement,
    /// An occurrence search needs a nonempty literal.
    EmptyPattern,
    /// Index past the final logical line.
    InvalidLine(Line),
    /// Outside the line content.
    InvalidColumn(Line),
    /// Scalar index past EOF.
    InvalidScalar(Scalar),
    /// UTF-16 index past EOF.
    InvalidUtf16(Utf16),
    /// Interior of a surrogate pair.
    SplitSurrogate(Utf16),
    /// Range end precedes start.
    Reversed(Byte, Byte),
    /// Ambiguous batch at this position.
    Overlap(Byte),
    /// Expected and observed snapshot stamps differ.
    Stale(Version, Version),
    /// Byte input is malformed, with length of the valid prefix.
    InvalidUtf8(usize),
    /// Non-retryable read failure.
    Read(std::io::ErrorKind),
    /// Payload or edit count exceeds admission limit.
    Limit,
    /// Version, ID or position overflow.
    Overflow,
    /// Inconsistent internal text or segmentation state.
    Invariant,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "text buffer: {self:?}")
    }
}
impl std::error::Error for Error {}
