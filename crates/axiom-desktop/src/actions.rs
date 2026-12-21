//! Native effects are issued here only after an explicit control action.
use crate::ui::locale::Msg;
use crate::{
    Result,
    editor::LOCAL,
    ui::{Act, EntryMode, Menu as Group, Overlay, Severity, node_id},
    window::App,
};
use Act::*;
use axiom_core::{
    Byte, TextBuffer, Version,
    command::{Arg, Budget, Call, Registry, Session, Source},
    cursor::SelectionSet,
};
use axiom_workspace::{
    DocumentId, Grant, Rules,
    runtime::{Handle, Loaded},
};
use std::time::Instant;
use winit::keyboard::{Key, ModifiersState, NamedKey as K};

pub struct Loading {
    task: Handle<Loaded>,
    base: Version,
    grant: Grant,
    cancelled: bool,
}
pub struct Field<'r> {
    buffer: TextBuffer,
    session: Session<'r>,
}
impl<'r> Field<'r> {
    pub fn new(reg: &'r Registry) -> Result<Self> {
        let buffer = TextBuffer::new()?;
        let session = Session::new(
            reg,
            SelectionSet::new(buffer.view(), Byte(0))?,
            LOCAL.access,
        )?;
        Ok(Self { buffer, session })
    }
}
impl App<'_, '_> {
    pub fn filter(&mut self, id: &str, s: Option<&str>) -> Result<()> {
        if !self.ui.field_mode.permits(id) {
            return Ok(());
        }
        let f = self.field.as_mut().ok_or("no field")?;
        let r = f.session.view().primary().selection.range();
        let retained = f.buffer.view().len_bytes() - (r.end.0 - r.start.0);
        if s == Some("") {
            return Ok(());
        }
        if s.is_some_and(|t| t.len() > 64 - retained || t.chars().any(char::is_control)) {
            self.ui
                .notify(self.shell.language.text(Msg::Limit), Severity::Warning);
            self.request();
            return Ok(());
        }
        f.session.dispatch(
            &mut f.buffer,
            Source::Keyboard,
            Call {
                arg: s.map_or(Arg::None, Arg::Text),
                ..Call::new(id)
            },
            &Budget::default(),
        )?;
        if s.is_some() || id.starts_with("editor.text.") {
            self.shell.field_hit = None;
        }
        self.refresh_field()
    }
    fn refresh_field(&mut self) -> Result<()> {
        let f = self.field.as_ref().ok_or("no field")?;
        self.shell.query.clear();
        self.shell.query.extend(f.buffer.view().chunks());
        if let Some(index) = crate::ui::component_index(&self.shell.query) {
            self.ui.outline.select(index, 100000);
        }
        self.shell.range = Some(f.session.view().primary().selection.range());
        self.shell.head = f.session.view().primary().selection.head.byte.0;
        self.request();
        Ok(())
    }
    pub fn outline(&mut self, delta: isize) {
        let o = &mut self.ui.outline;
        if o.expanded && self.shell.query.is_empty() {
            o.select(o.selected.saturating_add_signed(delta), 100000);
            self.ui.focus = Some(Choose(o.selected));
            self.request()
        }
    }
    fn dialog(&self) -> Result<rfd::FileDialog> {
        Ok(rfd::FileDialog::new().set_parent(self.window.as_deref().ok_or("no parent")?))
    }
    fn switch(&mut self, new: DocumentId, g: Grant, welcome: bool) -> Result<()> {
        let old = self.editor.id;
        if new != old {
            let input = self.editor.input(g.source)?;
            self.editor.host.exclusive()?.close(g, old, input)?;
            self.editor.id = new;
            self.view.scroll(-1e8, -1e12, 1);
            self.frame = None;
        }
        self.shell.items.clear();
        self.ui.welcome = welcome;
        self.ui.focus = None;
        self.changed();
        Ok(())
    }
    fn replace(&mut self, a: Act, source: Source) -> Result<()> {
        let g = Grant {
            source,
            destructive: true,
            ..LOCAL
        };
        match a {
            Quit => self.quit = true,
            New | Close => {
                if a == New && self.ui.welcome {
                    self.shell.items.clear();
                    self.ui.welcome = false;
                    self.ui.focus = None
                } else {
                    let new = self.editor.host.exclusive()?.new_document(
                        Grant {
                            destructive: false,
                            ..g
                        },
                        self.editor.start.elapsed().as_millis() as u64,
                    )?;
                    self.switch(new, g, a == Close)?
                }
            }
            Open => {
                if let Some(path) = self.dialog()?.pick_file() {
                    self.begin_load(path, source)?
                }
            }
            _ => return Err("invalid intent".into()),
        }
        Ok(())
    }
    pub fn begin_load(&mut self, path: std::path::PathBuf, source: Source) -> Result<()> {
        let grant = Grant { source, ..LOCAL };
        let task = self.editor.host.load(grant, path, None, None)?;
        self.loading = Some(Loading {
            task,
            base: self.editor.state()?.0.version(),
            grant,
            cancelled: false,
        });
        self.shell.progress = Some(self.shell.language.text(Msg::Opening).into());
        self.ui.focus = Some(Stop);
        self.request();
        Ok(())
    }
    pub fn poll_load(&mut self) -> Result<()> {
        let Some(job) = self.loading.take() else {
            return Ok(());
        };
        match job.task.poll() {
            Ok(None) => {
                if !job.cancelled && self.shell.sample_read(job.task.progress()) {
                    self.request();
                }
                self.loading = Some(job);
                Ok(())
            }
            done => {
                self.shell.progress = None;
                self.shell.read_percent = None;
                self.ui.focus = None;
                self.request();
                if job.cancelled {
                    return Ok(());
                }
                if self.editor.state()?.0.version() != job.base {
                    return Err("file changed".into());
                }
                let read = done?.ok_or("missing read")?.result?;
                let id = self.editor.host.install(job.grant, read)?;
                self.switch(
                    id,
                    Grant {
                        destructive: true,
                        ..job.grant
                    },
                    false,
                )
            }
        }
    }
    fn save(&mut self, source: Source, as_new: bool, follow: Option<Act>) -> Result<()> {
        let g = Grant { source, ..LOCAL };
        let id = self.editor.id;
        let input = self.editor.input(source)?;
        let path = self.editor.host.workspace().get(id)?.path();
        if as_new || path.is_none() {
            let Some(to) = self
                .dialog()?
                .set_title(self.shell.language.text(Msg::SaveTo))
                .save_file()
            else {
                return Ok(());
            };
            if Some(to.as_path()) != path {
                self.editor.host.save_as_new(g, id, input, &to)?;
            } else {
                self.editor.host.save(g, id, input, None)?;
            }
        } else {
            self.editor.host.save(g, id, input, None)?;
        }
        self.after_save = follow.map(|a| (a, source));
        self.changed();
        Ok(())
    }
    fn clipboard(&mut self) -> Result<&mut arboard::Clipboard> {
        if self.clipboard.is_none() {
            self.clipboard = Some(arboard::Clipboard::new()?)
        }
        Ok(self.clipboard.as_mut().ok_or("clipboard")?)
    }
    fn transfer(&mut self, a: Act, source: Source) -> Result<()> {
        const LIMIT: usize = 1 << 20;
        if a == Paste {
            let value = self.clipboard()?.get_text()?;
            if value.len() > LIMIT || value.contains('\0') {
                return Err("unsupported paste".into());
            }
            if !value.is_empty() {
                self.editor
                    .call("editor.text.insert", Arg::Text(&value), source)?
            }
        } else {
            let (s, set) = self.editor.state()?;
            let mut value = String::new();
            for c in set.cursors() {
                let r = c.selection.range();
                if r.is_empty() {
                    continue;
                }
                if !value.is_empty() {
                    value.push('\n')
                }
                if r.end.0 - r.start.0 > LIMIT.saturating_sub(value.len()) {
                    return Err("copy limit".into());
                }
                value.extend(s.slice(r)?.chunks())
            }
            if value.is_empty() {
                return Ok(());
            }
            // Native NUL-terminated formats can silently truncate a successful write.
            if value.contains('\0') {
                return Err("unsupported copy".into());
            }
            self.clipboard()?.set_text(value)?;
            if a == Cut {
                self.editor.call("editor.text.delete", Arg::None, source)?
            }
        }
        self.ui.focus = None;
        self.changed();
        Ok(())
    }
    fn popup(&mut self, m: Group, x: f32, y: f32) {
        self.ui.open(Overlay::Popup(m, x, y));
        self.ui.focus = Act::entries(m).iter().copied().find(|a| self.allowed(*a));
        self.request()
    }
    fn allowed(&self, a: Act) -> bool {
        if a == Filter && self.ui.field_mode == EntryMode::Disabled {
            return false;
        }
        a.enabled(&self.editor, self.loading.is_some())
            && !(self.ui.welcome && a.requires_document())
            && !(self.ui.gallery
                && matches!(
                    a,
                    Menu(
                        Group::File | Group::Edit | Group::Selection | Group::View | Group::Context
                    ) | New
                        | Open
                        | Save
                        | SaveAs
                        | Close
                        | Folder
                        | Copy
                        | Cut
                        | Paste
                        | All
                ))
    }
    pub fn activate(&mut self, a: Act, source: Source) -> Result<()> {
        if !self.allowed(a) || self.quit {
            return Ok(());
        }
        let modal = self.ui.overlay;
        if matches!(modal, Some(Overlay::Confirm(_))) && !matches!(a, Cancel | Save | Discard) {
            return Ok(());
        }
        if matches!(modal, Some(Overlay::Info)) && a != Cancel {
            return Ok(());
        }
        if modal.is_some() {
            self.ui.dismiss()
        }
        self.request();
        let g = Grant { source, ..LOCAL };
        match a {
            Menu(m) => {
                let r = self
                    .shell
                    .items
                    .iter()
                    .find(|i| i.action == a)
                    .map(|i| self.shell.orient(i.rect))
                    .unwrap_or_default();
                self.popup(m, r.0, r.1 + r.3)
            }
            About => self.ui.open(Overlay::Info),
            Cancel => {}
            Dismiss => {
                self.ui.clear_notice();
                self.ui.focus = None
            }
            Stop => {
                if let Some(job) = &mut self.loading {
                    job.cancelled = true;
                    job.task.cancel();
                    self.shell.read_percent = None;
                    self.shell.progress = Some(self.shell.language.text(Msg::Cancelling).into())
                }
            }
            Discard => {
                if let Some(Overlay::Confirm(next)) = modal {
                    self.replace(next, source)?
                }
            }
            Quit | New | Open | Close => {
                if self.editor.dirty() {
                    self.ui.open(Overlay::Confirm(a))
                } else {
                    self.replace(a, source)?
                }
            }
            Folder => {
                if let Some(p) = self.dialog()?.pick_folder() {
                    self.editor
                        .host
                        .exclusive()?
                        .add_root(g, &p, Rules::default())?;
                    self.ui.folder = true;
                    self.ui
                        .notify(self.shell.language.text(Msg::Added), Severity::Info)
                }
            }
            Save | SaveAs => {
                let follow = if let Some(Overlay::Confirm(action)) = modal {
                    Some(action)
                } else {
                    None
                };
                self.save(source, a == SaveAs, follow)?
            }
            Copy | Cut | Paste => {
                if self.transfer(a, source).is_err() {
                    self.ui
                        .notify(self.shell.language.text(Msg::Clipboard), Severity::Error);
                }
            }
            Undo | Redo | All | Word | Line | Clear => {
                self.editor
                    .call(a.command().ok_or("command")?, Arg::None, source)?;
                self.ui.focus = None;
                self.changed()
            }
            ZoomIn | ZoomOut => self.key(
                Key::Character(if a == ZoomIn { "+" } else { "-" }.into()),
                None,
                if cfg!(target_os = "macos") {
                    ModifiersState::SUPER
                } else {
                    ModifiersState::CONTROL
                },
            )?,
            Blink => {
                self.steady = !self.steady;
                self.changed()
            }
            Numbers => self.ui.relative = !self.ui.relative,
            Editor => self.ui.focus = None,
            Filter => self.ui.focus = Some(Filter),
            Mode(m) => {
                self.ui.field_mode = m;
                self.ui.focus = Some(Menu(Group::FieldMode))
            }
            Expand => {
                self.ui.outline.expanded = !self.ui.outline.expanded;
                self.ui.focus = Some(a)
            }
            Choose(n) => {
                self.ui.outline.select(n, 100000);
                self.ui.focus = Some(a)
            }
            Density(c) => self.ui.outline.compact = c,
            Horizontal | Vertical => {}
        }
        Ok(())
    }
    pub fn assist(&mut self, target: accesskit::NodeId, action: accesskit::Action) -> Result<()> {
        let Some(a) = self
            .shell
            .items
            .iter()
            .skip(self.shell.overlay_start)
            .find(|i| node_id(i.action) == target && i.enabled)
            .map(|i| i.action)
        else {
            return Ok(());
        };
        if !self.allowed(a)
            || self.ui.overlay != self.shell.presented_overlay
            || !self.preedit.is_empty()
        {
            return Ok(());
        }
        match action {
            accesskit::Action::Click => self.activate(a, Source::Assistive)?,
            accesskit::Action::Focus => {
                self.ui.focus = (a != Editor).then_some(a);
                self.request()
            }
            _ => {}
        }
        Ok(())
    }
    pub fn route(&mut self, key: Key, text: Option<&str>) -> Result<()> {
        self.ui.selecting = None;
        if !self.preedit.is_empty() {
            return Ok(());
        }
        let mods = self.mods;
        let shift = mods.shift_key();
        let cmd = if cfg!(target_os = "macos") {
            mods.super_key()
        } else {
            mods.control_key() && !mods.alt_key()
        };
        let named = match key {
            Key::Named(n) => Some(n),
            _ => None,
        };
        let run = Source::Keyboard;
        if self.loading.is_some() {
            if matches!(named, Some(K::Escape | K::Enter)) {
                self.activate(Stop, run)?
            }
            return Ok(());
        }
        if named == Some(K::Escape) && (self.ui.overlay.is_some() || self.ui.focus.is_some()) {
            self.ui.dismiss();
            self.request();
            return Ok(());
        }
        if let Some(Overlay::Popup(m, ..)) = self.ui.overlay {
            if !self.ui.gallery && matches!(named, Some(K::ArrowLeft | K::ArrowRight)) {
                let groups = [
                    Group::File,
                    Group::Edit,
                    Group::Selection,
                    Group::View,
                    Group::Help,
                ];
                let i = groups.iter().position(|n| *n == m).unwrap_or(0);
                return self.activate(
                    Menu(
                        groups[(i + if (named == Some(K::ArrowLeft)) != self.shell.rtl {
                            4
                        } else {
                            1
                        }) % 5],
                    ),
                    run,
                );
            }
        }
        if self.ui.overlay.is_none() {
            if named == Some(K::F5) {
                return self.key(key, text, mods);
            }
            if named == Some(K::Tab) && cmd && !self.ui.gallery {
                self.ui.focus = Some(Menu(Group::File));
                self.request();
                return Ok(());
            }
            if self.ui.focus == Some(Filter) && named != Some(K::Tab) {
                if let Some(a @ (Copy | Cut | Paste)) = key
                    .to_text()
                    .filter(|_| cmd)
                    .and_then(|s| Act::shortcut_action(s, shift))
                {
                    if a != Copy && self.ui.field_mode != EntryMode::Editable {
                        return Ok(());
                    }
                    if a == Paste {
                        let value = self.clipboard()?.get_text()?;
                        return self.filter("editor.text.insert", Some(&value));
                    }
                    if let Some(r) = self.shell.range.clone().filter(|r| !r.is_empty()) {
                        let selected = self
                            .shell
                            .query
                            .get(r.start.0..r.end.0)
                            .ok_or("selection")?
                            .to_owned();
                        self.clipboard()?.set_text(selected)?;
                        if a == Cut {
                            self.filter("editor.text.delete", None)?
                        }
                    }
                    return Ok(());
                }
                let id = match named {
                    Some(K::Backspace) => "editor.text.delete_backward",
                    Some(K::Delete) => "editor.text.delete_forward",
                    Some(K::ArrowLeft) if shift => "editor.selection.left",
                    Some(K::ArrowRight) if shift => "editor.selection.right",
                    Some(K::ArrowLeft) => "editor.cursor.left",
                    Some(K::ArrowRight) => "editor.cursor.right",
                    Some(K::Home) if shift => "editor.selection.line_start",
                    Some(K::End) if shift => "editor.selection.line_end",
                    Some(K::Home) => "editor.cursor.line_start",
                    Some(K::End) => "editor.cursor.line_end",
                    _ if cmd && key.to_text().is_some_and(|t| t.eq_ignore_ascii_case("a")) => {
                        "editor.selection.select_all"
                    }
                    _ => {
                        if let Some(t) = text.filter(|_| !cmd) {
                            self.filter("editor.text.insert", Some(t))?
                        }
                        return Ok(());
                    }
                };
                return self.filter(id, None);
            }
            if cmd {
                if let Some(a) = key.to_text().and_then(|s| Act::shortcut_action(s, shift)) {
                    return self.activate(a, run);
                }
            }
            if (named == Some(K::ContextMenu) || named == Some(K::F10) && shift)
                && !self.ui.welcome
                && !self.ui.gallery
            {
                let r = self.shell.orient(self.shell.editor);
                self.popup(Group::Context, r.0 + 18., r.1 + 18.);
                return Ok(());
            }
            if named == Some(K::F10) && self.ui.gallery {
                self.popup(Group::Help, 80. * self.shell.scale, 38. * self.shell.scale);
                return Ok(());
            }
            if named == Some(K::F10) && !self.ui.gallery {
                return self.activate(Menu(Group::File), run);
            }
            if matches!(self.ui.focus, Some(Choose(_) | Expand))
                && matches!(named, Some(K::ArrowRight | K::ArrowLeft))
            {
                self.ui.outline.expanded = (named == Some(K::ArrowRight)) != self.shell.rtl;
                self.ui.focus = Some(Expand);
                self.request();
                return Ok(());
            }
            if matches!(self.ui.focus, Some(Choose(_) | Expand))
                && matches!(
                    named,
                    Some(K::ArrowDown | K::ArrowUp | K::PageDown | K::PageUp | K::Home | K::End)
                )
            {
                self.outline(match named {
                    Some(K::Home) => -100000,
                    Some(K::End) => 100000,
                    Some(K::PageDown) => 6,
                    Some(K::PageUp) => -6,
                    Some(K::ArrowDown) => 1,
                    _ => -1,
                });
                return Ok(());
            }
        }
        if self.ui.overlay.is_some()
            || self.ui.focus.is_some()
            || self.ui.welcome
            || self.ui.gallery
        {
            if matches!(
                named,
                Some(K::Tab | K::ArrowDown | K::ArrowUp | K::ArrowLeft | K::ArrowRight)
            ) {
                if self.ui.overlay != self.shell.presented_overlay {
                    return Ok(());
                }
                let back = shift
                    || named == Some(K::ArrowUp)
                    || named
                        == Some(if self.shell.rtl {
                            K::ArrowRight
                        } else {
                            K::ArrowLeft
                        });
                self.ui.focus = self
                    .shell
                    .cycle(self.ui.focus, back)
                    .filter(|a| *a != Editor);
                self.request()
            } else if matches!(named, Some(K::Enter | K::Space)) {
                if let Some(a) = self.ui.focus {
                    return self.activate(a, run);
                }
            }
            return Ok(());
        }
        self.key(key, text, mods)
    }
    fn field_point(&mut self, x: f32, extend: bool) -> Result<()> {
        let id = if extend {
            "editor.selection.to"
        } else {
            "editor.cursor.to"
        };
        if !self.ui.field_mode.permits(id) {
            return Ok(());
        }
        let Some((row, origin)) = &self.shell.field_hit else {
            return Ok(());
        };
        let f = self.field.as_mut().ok_or("no field")?;
        let at = Byte(row.nearest(x - origin));
        if extend && at == f.session.view().primary().selection.head.byte {
            return Ok(());
        }
        let arg = Arg::Position(f.buffer.view().scalar_position(at)?);
        f.session.dispatch(
            &mut f.buffer,
            Source::Pointer,
            Call {
                arg,
                ..Call::new(id)
            },
            &Budget::default(),
        )?;
        self.ui.selecting = Some((Filter, f.buffer.view().version()));
        self.refresh_field()
    }
    fn extend_pointer(&mut self, x: f32, y: f32) -> Result<()> {
        let (s, v) = self.editor.state()?;
        let r = self.shell.editor;
        let Some(at) = self
            .frame
            .as_ref()
            .and_then(|f| f.hit(s, &self.view, x - r.0, y - r.1).ok())
        else {
            return Ok(());
        };
        if at != v.primary().selection.head.byte {
            let pos = s.scalar_position(at)?;
            self.editor
                .call("editor.selection.to", Arg::Position(pos), Source::Pointer)?;
            self.ui.last_click = None;
            self.changed();
        }
        Ok(())
    }
    pub fn motion(&mut self, x: f32, y: f32) -> Result<()> {
        self.pointer = Some((x, y));
        if let Some((a, base)) = self.ui.selecting {
            let current = match a {
                Editor if self.ui.focus.is_none() => Some(self.editor.state()?.0.version()),
                Filter if self.ui.focus == Some(Filter) => {
                    self.field.as_ref().map(|f| f.buffer.view().version())
                }
                _ => None,
            };
            if current != Some(base)
                || self.ui.overlay.is_some()
                || !self.preedit.is_empty()
                || self.loading.is_some()
                || !self.allowed(a)
            {
                self.ui.selecting = None;
            } else if self.shell.hit(x, y) == Some(a) {
                return if a == Filter {
                    self.field_point(x, true)
                } else {
                    self.extend_pointer(x, y)
                };
            }
        }
        if let Some((a, p, unit)) = self.ui.drag {
            let delta = (if a == Vertical { y } else { x } - p) as f64 * unit;
            self.ui.drag = Some((a, if a == Vertical { y } else { x }, unit));
            return if a == Vertical {
                self.scroll(0., delta * self.view.height_px() as f64)
            } else {
                self.scroll(delta, 0.)
            };
        }
        let hit = self.shell.hit(x, y);
        if hit != self.ui.hover {
            self.ui.hover = hit;
            self.ui.tooltip_visible = false;
            self.ui.tip = hit
                .filter(|a| !matches!(a, Editor | Vertical | Horizontal))
                .map(|_| Instant::now() + crate::tokens::TOOLTIP);
            if let Some(w) = &self.window {
                w.set_cursor(if matches!(hit, Some(Editor | Filter)) {
                    winit::window::CursorIcon::Text
                } else {
                    winit::window::CursorIcon::Default
                })
            }
            self.request()
        }
        Ok(())
    }
    pub fn pointer_event(&mut self, right: bool, left: bool, down: bool) -> Result<()> {
        if left || right {
            self.ui.selecting = None;
            self.ui.drag = None;
        }
        let Some((x, y)) = self.pointer else {
            return Ok(());
        };
        if self.ui.overlay != self.shell.presented_overlay {
            return Ok(());
        }
        let hit = self.shell.hit(x, y);
        if right && down && hit == Some(Editor) && self.loading.is_none() {
            self.popup(
                Group::Context,
                if self.shell.rtl {
                    self.shell.width as f32 - x
                } else {
                    x
                },
                y,
            );
            return Ok(());
        }
        if !left {
            return Ok(());
        }
        self.request();
        if !down {
            self.ui.drag = None;
            if let Some(a) = self.ui.pressed.take().filter(|a| Some(*a) == hit) {
                self.activate(a, Source::Pointer)?
            }
        } else if let Some(a) = hit.filter(|a| self.allowed(*a)) {
            match a {
                Filter => {
                    self.ui.focus = Some(Filter);
                    self.field_point(x, self.mods.shift_key())?;
                }
                Editor => {
                    self.ui.focus = None;
                    if self.mods.shift_key() && !self.mods.alt_key() {
                        self.ui.last_click = None;
                        self.extend_pointer(x, y)?;
                        self.ui.selecting = Some((Editor, self.editor.state()?.0.version()));
                        return Ok(());
                    }
                    let r = self.shell.editor;
                    self.click(x - r.0, y - r.1, self.mods.alt_key())?;
                    let (s, v) = self.editor.state()?;
                    let at = v.primary().selection.head.byte;
                    let now = Instant::now();
                    if self.mods.alt_key() {
                        self.ui.last_click = None
                    } else if self.ui.last_click.is_some_and(|(time, base, byte)| {
                        base == s.version()
                            && byte == at
                            && now.duration_since(time).as_millis() <= 400
                    }) {
                        self.ui.last_click = None;
                        self.activate(Word, Source::Pointer)?
                    } else {
                        self.ui.selecting = Some((Editor, s.version()));
                        self.ui.last_click = Some((now, s.version(), at))
                    }
                }
                Vertical => self.ui.drag = Some((a, y, self.shell.vertical)),
                Horizontal => self.ui.drag = Some((a, x, self.shell.horizontal)),
                _ => {
                    self.ui.pressed = Some(a);
                    if !matches!(a, Menu(_)) {
                        self.ui.focus = Some(a)
                    }
                }
            }
        } else if hit.is_none() && matches!(self.ui.overlay, Some(Overlay::Popup(..))) {
            self.ui.dismiss()
        }
        Ok(())
    }
}
