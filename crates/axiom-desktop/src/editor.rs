//! Only this adapter constructs command input. A successful edit never implies a save.
use crate::Result;
use axiom_core::{
    Byte, Snapshot,
    command::{Access, Arg, Budget, Call, Source},
    cursor::SelectionSet,
    history::Input,
};
use axiom_workspace::{DocumentId, Grant, ViewId, runtime::Host};
use std::time::Instant;

pub const LOCAL: Grant = Grant {
    source: Source::Keyboard,
    access: Access {
        read: true,
        write: true,
        interact: true,
        disabled: false,
        read_only: false,
    },
    destructive: false,
    basic_metadata: true,
};
pub struct Editor<'a, 'r> {
    pub host: Host<'a, 'r>,
    pub id: DocumentId,
    pub start: Instant,
}
impl Editor<'_, '_> {
    pub fn state(&self) -> Result<(&Snapshot, &SelectionSet)> {
        let t = self.host.workspace().get(self.id)?.history();
        Ok((t.snapshot(), t.view(ViewId(1))?.view()))
    }
    pub fn dirty(&self) -> bool {
        if let Ok(d) = self.host.workspace().get(self.id) {
            if d.path().is_none()
                && d.history().snapshot().is_empty()
                && !d.history().can_undo()
                && d.history().redo_target().is_none()
            {
                return false;
            }
        }
        self.host
            .workspace()
            .get(self.id)
            .map_or(true, |d| d.dirty())
    }
    pub fn input(&self, source: Source) -> Result<Input> {
        let view = ViewId(1);
        let base = self
            .host
            .workspace()
            .get(self.id)?
            .history()
            .view(view)?
            .stamp();
        Ok(Input {
            base,
            view,
            source,
            millis: self.start.elapsed().as_millis() as u64,
        })
    }
    pub fn call(&mut self, id: &str, arg: Arg<'_>, source: Source) -> Result<()> {
        self.host.execute(
            self.id,
            self.input(source)?,
            Call {
                arg,
                ..Call::new(id)
            },
            &Budget::default(),
        )?;
        Ok(())
    }
    pub fn key(&mut self, id: &str) -> Result<()> {
        if id == "document.save" {
            self.host
                .save(LOCAL, self.id, self.input(Source::Keyboard)?, None)?;
            return Ok(());
        }
        self.call(id, Arg::None, Source::Keyboard)
    }
    pub fn insert(&mut self, text: &str) -> Result<()> {
        self.call("editor.text.insert", Arg::Text(text), Source::Keyboard)
    }
    pub fn point(&mut self, at: Byte, add: bool) -> Result<()> {
        if add {
            self.call("editor.multicursor.add", Arg::At(at), Source::Pointer)
        } else {
            let pos = self.state()?.0.scalar_position(at)?;
            self.call("editor.cursor.to", Arg::Position(pos), Source::Pointer)
        }
    }
    pub fn tick(&mut self) -> Result<()> {
        self.host.poll(self.start.elapsed().as_millis() as u64)?;
        Ok(())
    }
}
