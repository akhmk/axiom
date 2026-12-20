//! Local host adapter for AXIOM. See docs/engineering/WORKSPACE.md.
mod disk;
mod documents;
pub mod runtime;
mod tree;
mod vault;
use axiom_core::{Snapshot, TextBuffer, history::Fault};
pub use disk::{Encoding, FileId, Revision, decode, encode, revision};
pub use documents::*;
use std::{
    io,
    path::{Path, PathBuf},
};
pub use tree::*;
pub use vault::*;

/// Diagnostics never carry paths, OS messages, credentials or source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// Operation failed before publication. Preserve native code if available.
    Io(io::ErrorKind, Option<i32>),
    /// Destination may already have changed. Reconcile before retrying.
    Uncertain,
    /// Check the staged sibling before retrying.
    Staged(io::ErrorKind, Option<i32>),
    /// Document, view, root or file changed.
    Conflict,
    /// Resource limit exceeded.
    Limit,
    /// Missing grant or denied policy.
    Denied,
    /// Existing operation or lease.
    Busy,
    /// Missing document, root or record.
    Missing,
    /// Unsupported native path.
    Path,
    /// Unsupported object, link or device.
    Kind,
    /// Alias or linked file cannot be replaced independently.
    Alias,
    /// Existing destination requires a matched expected revision.
    Exists,
    /// Read-only or unsupported metadata.
    Metadata,
    /// Invalid encoded text or incompatible signature.
    Encoding,
    /// Unsupported binary or ambiguous control data.
    Binary,
    /// Invalid untrusted configuration.
    Config,
    /// Interrupted traversal.
    Cancelled,
    /// Unsupported or corrupt protected record.
    Corrupt,
    /// Host must reconcile a damaged slot.
    Damaged,
    /// Invalid selection or failed text operation.
    Text,
    /// Command or history rejected.
    History(Fault),
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "workspace {self:?}")
    }
}
impl std::error::Error for Error {}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::Io(e.kind(), e.raw_os_error())
    }
}
impl From<Fault> for Error {
    fn from(e: Fault) -> Self {
        Self::History(e)
    }
}
impl From<axiom_core::Error> for Error {
    fn from(e: axiom_core::Error) -> Self {
        if matches!(e, axiom_core::Error::Limit) {
            Self::Limit
        } else {
            Self::Text
        }
    }
}
/// Result of a host operation.
pub type Result<T> = std::result::Result<T, Error>;
fn random() -> Result<u128> {
    let mut b = [0; 16];
    getrandom::fill(&mut b).map_err(|_| Error::Denied)?;
    Ok(u128::from_le_bytes(b))
}
