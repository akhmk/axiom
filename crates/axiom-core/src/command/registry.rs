//! Immutable core definitions. No executable extension registrations.
use super::{Failure, Mode};
use crate::{
    Byte, Position, Scalar,
    cursor::{
        Collapse,
        Direction::*,
        Motion::{self, Document, Grapheme, Line, NonBlank, Vertical, Word},
        Occurrence, SelectionId, WordPolicy,
    },
};
use std::collections::BTreeMap;

pub(super) const IDENT: WordPolicy<'static> = WordPolicy::Identifier("_");
const PART: WordPolicy<'static> = WordPolicy::Subword("_-");

/// Schema major one uses exactly one tagged argument. No implicit coercions.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Arg<'a> {
    /// No payload.
    None,
    /// UTF-8 insertion or occurrence literal. Never retained for replay.
    Text(&'a str),
    /// Absolute byte in the stamped snapshot.
    At(Byte),
    /// Exact logical position.
    Position(Position<Scalar>),
    /// Local identity in this view.
    Id(SelectionId),
    /// Selection edge.
    Edge(Collapse),
    /// Explicit mode transition.
    Mode(Mode),
}

/// Discoverable argument tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Schema {
    /// No fields.
    Empty,
    /// Nonempty UTF-8.
    Text,
    /// Absolute byte.
    Byte,
    /// Line and scalar.
    Position,
    /// Selection identity.
    Selection,
    /// Collapse edge.
    Edge,
    /// Destination mode.
    Mode,
}

/// Effects determine minimum grants, independent of spelling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// Reads the document and updates the view.
    View,
    /// Also modifies the document through a single in-memory batch.
    Edit,
    /// Updates only interaction mode.
    Mode,
}

#[derive(Clone, Copy)]
pub(super) enum Op {
    Move(Motion<'static>, bool),
    To(bool),
    SelectWord,
    Lines,
    All,
    Reverse,
    CollapseTo,
    Clear,
    Add,
    Remove,
    Primary,
    Find(Occurrence),
    Insert,
    Replace,
    Delete,
    Erase(Motion<'static>),
    Newline,
    Tab,
    DeleteLine,
    Duplicate,
    Enter,
    Exit,
    Travel(bool),
    Host(bool),
}
use Op::*;
/// Public metadata for one synchronous, visible, nondeprecated builtin.
pub struct Definition {
    /// Permanent English-independent key, also the localization lookup key.
    pub id: &'static str,
    /// English fallback accessible action label.
    pub title: &'static str,
    pub(super) op: Op,
}
impl Definition {
    /// Supported wire schema major.
    pub const MAJOR: u16 = 1;
    /// Required capabilities and history classification.
    pub fn effect(&self) -> Effect {
        match self.op {
            Host(write) => {
                if write {
                    Effect::Edit
                } else {
                    Effect::View
                }
            }
            Travel(_) | Insert | Replace | Delete | Erase(_) | Newline | Tab | DeleteLine
            | Duplicate => Effect::Edit,
            Enter | Exit => Effect::Mode,
            Move(..) | To(_) | SelectWord | Lines | All | Reverse | CollapseTo | Clear | Add
            | Remove | Primary | Find(_) => Effect::View,
        }
    }
    /// Required argument.
    pub fn schema(&self) -> Schema {
        match self.op {
            Add => Schema::Byte,
            To(_) => Schema::Position,
            Remove | Primary => Schema::Selection,
            CollapseTo => Schema::Edge,
            Find(_) | Insert | Replace => Schema::Text,
            Enter => Schema::Mode,
            _ => Schema::Empty,
        }
    }
    /// Accepts an explicit count greater than one.
    pub fn counted(&self) -> bool {
        matches!(self.op, Move(..) | Erase(_) | Insert | Newline | Tab)
    }
    /// Safe to retain in a structured macro or repeat slot.
    pub fn recordable(&self) -> bool {
        self.schema() == Schema::Empty
            && self.effect() != Effect::Mode
            && !matches!(self.op, Travel(_) | Host(_))
    }
    /// Argument and resource checks. Coordinate admission belongs to planning.
    pub fn validate(&self, major: u16, arg: Arg<'_>, count: usize) -> Result<(), Failure> {
        if major != Self::MAJOR {
            return Err(Failure::Unsupported);
        }
        if count > 10_000 {
            return Err(Failure::Limit);
        }
        if count == 0 || count > 1 && !self.counted() {
            return Err(Failure::Arguments);
        }
        let tag = match arg {
            Arg::None => Schema::Empty,
            Arg::Text(t) => {
                if t.is_empty() {
                    return Err(Failure::Arguments);
                }
                if t.len() > (1 << 20) / count {
                    return Err(Failure::Limit);
                }
                Schema::Text
            }
            Arg::At(_) => Schema::Byte,
            Arg::Position(_) => Schema::Position,
            Arg::Id(_) => Schema::Selection,
            Arg::Edge(_) => Schema::Edge,
            Arg::Mode(_) => Schema::Mode,
        };
        if tag != self.schema() {
            return Err(Failure::Arguments);
        }
        Ok(())
    }
}
macro_rules! commands {
 ($(($key:literal,$title:literal,$op:expr)),+ $(,)?) => {
 static DEFINITIONS: &[Definition]=&[$(Definition {id:concat!("editor.",$key),title:$title,op:$op}),+];
 }
}
commands!(
    ("cursor.left", "Move left", Move(Grapheme(Backward), false)),
    ("cursor.right", "Move right", Move(Grapheme(Forward), false)),
    ("cursor.up", "Move up", Move(Vertical(Backward), false)),
    ("cursor.down", "Move down", Move(Vertical(Forward), false)),
    (
        "cursor.word_previous",
        "Move to previous word boundary",
        Move(Word(Backward, IDENT), false)
    ),
    (
        "cursor.word_next",
        "Move to next word boundary",
        Move(Word(Forward, IDENT), false)
    ),
    (
        "cursor.subword_previous",
        "Move to previous subword",
        Move(Word(Backward, PART), false)
    ),
    (
        "cursor.subword_next",
        "Move to next subword",
        Move(Word(Forward, PART), false)
    ),
    (
        "cursor.line_start",
        "Move to line start",
        Move(Line(Backward), false)
    ),
    (
        "cursor.line_end",
        "Move to line end",
        Move(Line(Forward), false)
    ),
    (
        "cursor.first_nonblank",
        "Move to first nonblank",
        Move(NonBlank(Forward), false)
    ),
    (
        "cursor.document_start",
        "Move to document start",
        Move(Document(Backward), false)
    ),
    (
        "cursor.document_end",
        "Move to document end",
        Move(Document(Forward), false)
    ),
    (
        "selection.left",
        "Extend left",
        Move(Grapheme(Backward), true)
    ),
    (
        "selection.right",
        "Extend right",
        Move(Grapheme(Forward), true)
    ),
    ("selection.up", "Extend up", Move(Vertical(Backward), true)),
    (
        "selection.down",
        "Extend down",
        Move(Vertical(Forward), true)
    ),
    (
        "selection.word_previous",
        "Extend to previous word boundary",
        Move(Word(Backward, IDENT), true)
    ),
    (
        "selection.word_next",
        "Extend to next word boundary",
        Move(Word(Forward, IDENT), true)
    ),
    (
        "selection.subword_previous",
        "Extend to previous subword",
        Move(Word(Backward, PART), true)
    ),
    (
        "selection.subword_next",
        "Extend to next subword",
        Move(Word(Forward, PART), true)
    ),
    (
        "selection.line_start",
        "Extend to line start",
        Move(Line(Backward), true)
    ),
    (
        "selection.line_end",
        "Extend to line end",
        Move(Line(Forward), true)
    ),
    (
        "selection.first_nonblank",
        "Extend to first nonblank",
        Move(NonBlank(Forward), true)
    ),
    (
        "selection.document_start",
        "Extend to document start",
        Move(Document(Backward), true)
    ),
    (
        "selection.document_end",
        "Extend to document end",
        Move(Document(Forward), true)
    ),
    ("cursor.to", "Move to exact logical position", To(false)),
    (
        "selection.to",
        "Extend selection to exact logical position",
        To(true)
    ),
    ("selection.word", "Select current identifier", SelectWord),
    ("selection.line", "Select logical line", Lines),
    ("selection.select_all", "Select entire document", All),
    ("selection.reverse", "Reverse anchor and head", Reverse),
    ("selection.collapse", "Collapse to edge", CollapseTo),
    ("multicursor.clear", "Keep primary cursor", Clear),
    ("multicursor.add", "Add caret at byte", Add),
    ("multicursor.remove", "Remove cursor", Remove),
    ("multicursor.primary", "Change primary cursor", Primary),
    (
        "multicursor.next",
        "Add next occurrence",
        Find(Occurrence::Add(Forward))
    ),
    (
        "multicursor.previous",
        "Add previous occurrence",
        Find(Occurrence::Add(Backward))
    ),
    (
        "multicursor.all",
        "Select all occurrences",
        Find(Occurrence::All)
    ),
    (
        "multicursor.skip",
        "Skip to next occurrence",
        Find(Occurrence::Skip(Forward))
    ),
    ("text.insert", "Insert text", Insert),
    ("text.replace", "Replace selected ranges", Replace),
    ("text.delete", "Delete selected ranges", Delete),
    (
        "text.delete_backward",
        "Delete backward",
        Erase(Grapheme(Backward))
    ),
    (
        "text.delete_forward",
        "Delete forward",
        Erase(Grapheme(Forward))
    ),
    (
        "text.delete_previous_word",
        "Delete to previous identifier boundary",
        Erase(Word(Backward, IDENT))
    ),
    (
        "text.delete_next_word",
        "Delete to next identifier boundary",
        Erase(Word(Forward, IDENT))
    ),
    ("text.newline", "Insert line break", Newline),
    ("text.tab", "Insert tab", Tab),
    ("text.delete_line", "Delete logical line", DeleteLine),
    ("text.duplicate", "Duplicate selections or lines", Duplicate),
    ("mode.enter", "Enter interaction mode", Enter),
    ("mode.exit", "Return to previous mode", Exit),
);

/// Canonical lowercase dotted ASCII segments. Reject confusables and empty names.
pub fn valid_id(id: &str) -> bool {
    id.len() <= 128
        && id.contains('.')
        && id.split('.').all(|p| {
            p.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
                && p.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        })
}
enum Entry {
    Builtin(&'static Definition),
    Reserved(u64),
}
/// Host-owned deterministic index. Reservation never grants execution.
pub struct Registry(BTreeMap<String, Entry>);
impl Registry {
    /// Host-only actions with typed arguments supplied separately by the workspace owner.
    /// A session can authorize these actions but never execute a filesystem effect.
    pub fn with_workspace() -> Result<Self, Failure> {
        let mut r = Self::with_history()?;
        static HOST: &[Definition] = &[
            Definition {
                id: "document.new",
                title: "new document",
                op: Host(false),
            },
            Definition {
                id: "document.recover",
                title: "Inspect protected session",
                op: Host(false),
            },
            Definition {
                id: "document.open",
                title: "open document",
                op: Host(false),
            },
            Definition {
                id: "document.close",
                title: "close document",
                op: Host(false),
            },
            Definition {
                id: "document.save",
                title: "save document",
                op: Host(true),
            },
            Definition {
                id: "document.save_as",
                title: "save as document",
                op: Host(true),
            },
            Definition {
                id: "document.copy",
                title: "copy document",
                op: Host(true),
            },
            Definition {
                id: "document.reload",
                title: "reload document",
                op: Host(true),
            },
            Definition {
                id: "workspace.add_root",
                title: "add root workspace",
                op: Host(false),
            },
            Definition {
                id: "workspace.remove_root",
                title: "remove root workspace",
                op: Host(false),
            },
            Definition {
                id: "filesystem.create_directory",
                title: "create directory filesystem",
                op: Host(true),
            },
            Definition {
                id: "filesystem.copy",
                title: "copy filesystem",
                op: Host(true),
            },
            Definition {
                id: "filesystem.move",
                title: "move filesystem",
                op: Host(true),
            },
            Definition {
                id: "filesystem.delete",
                title: "delete filesystem",
                op: Host(true),
            },
        ];
        for def in HOST {
            r.insert(def.id, Entry::Builtin(def))?
        }
        Ok(r)
    }
    /// Also admit commands implemented by the document history owner.
    pub fn with_history() -> Result<Self, Failure> {
        static TRAVEL: [Definition; 2] = [
            Definition {
                id: "editor.history.undo",
                title: "Undo last edit group",
                op: Travel(false),
            },
            Definition {
                id: "editor.history.redo",
                title: "Redo selected edit group",
                op: Travel(true),
            },
        ];
        let mut r = Self::new()?;
        for d in &TRAVEL {
            r.insert(d.id, Entry::Builtin(d))?
        }
        Ok(r)
    }
    /// Validate the entire builtin table once before use.
    pub fn new() -> Result<Self, Failure> {
        let mut r = Self(BTreeMap::new());
        for d in DEFINITIONS {
            r.insert(d.id, Entry::Builtin(d))?
        }
        Ok(r)
    }
    fn insert(&mut self, id: &str, e: Entry) -> Result<(), Failure> {
        if !valid_id(id) {
            return Err(Failure::Identifier);
        }
        if self.0.contains_key(id) {
            return Err(Failure::Duplicate);
        }
        if self.0.len() >= 16_384 {
            return Err(Failure::Limit);
        }
        self.0.insert(id.to_owned(), e);
        Ok(())
    }
    /// Reserve ext.publisher.package.name for a verified host generation.
    /// The host supplies the authenticated two-segment owner, never the manifest.
    pub fn reserve(&mut self, owner: &str, id: &str, generation: u64) -> Result<(), Failure> {
        if !valid_id(owner)
            || owner.split('.').count() != 2
            || !id.starts_with(&format!("ext.{owner}."))
        {
            return Err(Failure::Denied);
        }
        self.insert(id, Entry::Reserved(generation))
    }
    /// Expire a host-unique generation. Core entries cannot be removed.
    pub fn expire(&mut self, generation: u64) {
        self.0
            .retain(|_, v| !matches!(v,Entry::Reserved(g) if *g==generation))
    }
    /// Discover implemented commands in ID order.
    pub fn commands(&self) -> impl Iterator<Item = &'static Definition> + '_ {
        self.0.values().filter_map(|e| match e {
            Entry::Builtin(d) => Some(*d),
            _ => None,
        })
    }
    /// Resolve implemented commands only.
    pub fn lookup(&self, id: &str) -> Result<&'static Definition, Failure> {
        if !valid_id(id) {
            return Err(Failure::Identifier);
        }
        match self.0.get(id) {
            Some(Entry::Builtin(d)) => Ok(d),
            Some(Entry::Reserved(_)) => Err(Failure::Unsupported),
            None => Err(Failure::Unknown),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unique() -> Result<(), Failure> {
        let mut r = Registry::new()?;
        assert_eq!(r.commands().count(), 54);
        assert_eq!(
            r.insert(DEFINITIONS[0].id, Entry::Reserved(0)),
            Err(Failure::Duplicate)
        );
        Ok(())
    }
}
