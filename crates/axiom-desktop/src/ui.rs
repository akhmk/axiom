//! Foreground-only interaction state. Controls carry typed actions, never grants.
#[path = "locale.rs"]
pub mod locale;
use crate::{
    editor::Editor as Document,
    layout::{Frame, Layout, Row, Viewport},
    scene::Color,
    tokens::*,
};
use accesskit::{Action as Assist, Node, NodeId, Rect as Bounds, Role, Tree, TreeUpdate};
use axiom_core::command::Source;
use axiom_workspace::{Encoding, ViewId};
use cosmic_text::Wrap;
use locale::{Language, Msg};
use std::{borrow::Cow, collections::HashMap, fmt::Write, rc::Rc, time::Instant};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Menu {
    File,
    Edit,
    Selection,
    View,
    Help,
    Context,
    FieldMode,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EntryMode {
    #[default]
    Editable,
    ReadOnly,
    Disabled,
}
impl EntryMode {
    pub fn permits(self, id: &str) -> bool {
        match self {
            Self::Editable => true,
            Self::ReadOnly => {
                id.starts_with("editor.cursor.") || id.starts_with("editor.selection.")
            }
            Self::Disabled => false,
        }
    }
}
use self::Menu::*;
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Act {
    Editor,
    Menu(Menu),
    New,
    Open,
    Folder,
    Save,
    SaveAs,
    Close,
    Quit,
    Undo,
    Redo,
    Copy,
    Cut,
    Paste,
    All,
    Word,
    Line,
    Clear,
    ZoomIn,
    ZoomOut,
    Blink,
    Numbers,
    About,
    Cancel,
    Discard,
    Stop,
    Vertical,
    Horizontal,
    Filter,
    Expand,
    Choose(usize),
    Density(bool),
    Mode(EntryMode),
    Dismiss,
}
use Act::*;
pub const FILE: &[Act] = &[New, Open, Folder, Save, SaveAs, Close, Quit];
pub const EDIT: &[Act] = &[Undo, Redo, Cut, Copy, Paste, All];
impl Act {
    pub fn requires_document(self) -> bool {
        matches!(
            self,
            Undo | Redo | Save | SaveAs | Close | Copy | Cut | Paste | All | Word | Line | Clear
        )
    }
    pub fn entries(m: Menu) -> &'static [Self] {
        match m {
            File => FILE,
            Edit | Context => EDIT,
            Selection => &[All, Word, Line, Clear],
            View => &[ZoomIn, ZoomOut, Numbers, Blink],
            Help => &[About],
            FieldMode => &[
                Mode(EntryMode::Editable),
                Mode(EntryMode::ReadOnly),
                Mode(EntryMode::Disabled),
            ],
        }
    }
    pub fn command(self) -> Option<&'static str> {
        Some(match self {
            New => "document.new",
            Open => "document.open",
            Save => "document.save",
            SaveAs => "document.save_as",
            Close => "document.close",
            Undo => "editor.history.undo",
            Redo => "editor.history.redo",
            Cut => "editor.text.delete",
            Paste => "editor.text.insert",
            All => "editor.selection.select_all",
            Word => "editor.selection.word",
            Line => "editor.selection.line",
            Clear => "editor.multicursor.clear",
            _ => return None,
        })
    }
    pub fn enabled(self, e: &Document<'_, '_>, loading: bool) -> bool {
        if loading && !matches!(self, Stop | Dismiss) {
            return false;
        }
        if e.host.busy()
            && matches!(
                self,
                Open | Folder | New | Close | Quit | Save | SaveAs | Discard
            )
        {
            return false;
        }
        let Ok(doc) = e.host.workspace().get(e.id) else {
            return false;
        };
        let t = doc.history();
        let Ok(s) = t.view(ViewId(1)) else {
            return false;
        };
        let command = if self == Save && doc.path().is_none() {
            SaveAs.command()
        } else {
            self.command()
        };
        if command.is_some_and(|id| {
            s.definition(id)
                .and_then(|d| s.availability(Source::Keyboard, d))
                .is_err()
        }) {
            return false;
        }
        match self {
            Undo => t.can_undo(),
            Redo => t.redo_target().is_some(),
            Copy | Cut => s
                .view()
                .cursors()
                .iter()
                .any(|c| !c.selection.range().is_empty()),
            Clear => s.view().cursors().len() > 1,
            _ => true,
        }
    }
    pub fn label(self, language: Language) -> &'static str {
        language.text(match self {
            Editor => Msg::Editor,
            Menu(m) => match m {
                File => Msg::File,
                Edit => Msg::Edit,
                Selection => Msg::Selection,
                View => Msg::View,
                Help => Msg::Help,
                Context => Msg::Context,
                FieldMode => Msg::FieldMode,
            },
            New => Msg::New,
            Open => Msg::Open,
            Folder => Msg::Folder,
            Save => Msg::Save,
            SaveAs => Msg::SaveAs,
            Close => Msg::Close,
            Quit => Msg::Quit,
            Undo => Msg::Undo,
            Redo => Msg::Redo,
            Copy => Msg::Copy,
            Cut => Msg::Cut,
            Paste => Msg::Paste,
            All => Msg::All,
            Word => Msg::Word,
            Line => Msg::Line,
            Clear => Msg::Clear,
            ZoomIn => Msg::ZoomIn,
            ZoomOut => Msg::ZoomOut,
            Blink => Msg::Blink,
            Numbers => Msg::Numbers,
            About => Msg::About,
            Cancel => Msg::Cancel,
            Discard => Msg::Discard,
            Stop => Msg::Stop,
            Vertical => Msg::Vertical,
            Horizontal => Msg::Horizontal,
            Filter => Msg::Filter,
            Mode(EntryMode::Editable) => Msg::Editable,
            Mode(EntryMode::ReadOnly) => Msg::ReadOnly,
            Mode(EntryMode::Disabled) => Msg::Disabled,
            Expand => Msg::Expand,
            Choose(_) => Msg::Item,
            Density(true) => Msg::Compact,
            Density(false) => Msg::Balanced,
            Dismiss => Msg::Dismiss,
        })
    }
    pub fn shortcut(self) -> &'static str {
        match self {
            New => "N",
            Open => "O",
            Folder => "Shift+O",
            Save => "S",
            SaveAs => "Shift+S",
            Close => "W",
            Quit => "Q",
            Undo => "Z",
            Redo => "Shift+Z",
            Copy => "C",
            Cut => "X",
            Paste => "V",
            All => "A",
            ZoomIn => "+",
            ZoomOut => "-",
            _ => "",
        }
    }
    fn hint(self) -> String {
        if self.shortcut().is_empty() {
            String::new()
        } else {
            format!(
                "{}+{}",
                if cfg!(target_os = "macos") {
                    "Cmd"
                } else {
                    "Ctrl"
                },
                self.shortcut()
            )
        }
    }
    pub fn shortcut_action(s: &str, shift: bool) -> Option<Self> {
        let key = if s == "=" { "+" } else { s };
        if key.eq_ignore_ascii_case("y") {
            return Some(Redo);
        }
        FILE.iter()
            .chain(EDIT)
            .chain(&[ZoomIn, ZoomOut])
            .copied()
            .find(|a| {
                let sh = a.shortcut();
                !sh.is_empty()
                    && sh.trim_start_matches("Shift+").eq_ignore_ascii_case(key)
                    && (key == "+" || shift == sh.starts_with("Shift+"))
            })
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect(pub f32, pub f32, pub f32, pub f32);
impl Rect {
    pub fn has(self, x: f32, y: f32) -> bool {
        x >= self.0 && y >= self.1 && x < self.0 + self.2 && y < self.1 + self.3
    }
    fn inset(self, p: f32) -> Self {
        Self(
            self.0 + p,
            self.1 + p,
            (self.2 - 2. * p).max(0.),
            (self.3 - 2. * p).max(0.),
        )
    }
    pub fn place(self, width: f32, height: f32) -> Self {
        let w = self.2.min(width);
        let h = self.3.min(height);
        Self(
            self.0.clamp(0., width - w),
            self.1.clamp(0., height - h),
            w,
            h,
        )
    }
    pub fn array(self) -> [f32; 4] {
        [self.0, self.1, self.2, self.3]
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Overlay {
    Popup(Menu, f32, f32),
    Confirm(Act),
    Info,
}
#[derive(Default)]
pub struct Outline {
    pub expanded: bool,
    pub first: usize,
    pub selected: usize,
    pub compact: bool,
}
impl Outline {
    pub fn visible(&self, count: usize) -> std::ops::Range<usize> {
        self.first.min(count)..self.first.saturating_add(6).min(count)
    }
    pub fn select(&mut self, n: usize, count: usize) {
        self.selected = n.min(count.saturating_sub(1));
        self.first = self
            .first
            .clamp(self.selected.saturating_sub(5), self.selected)
            .min(count.saturating_sub(6))
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Severity {
    Info,
    Success,
    Warning,
    Error,
    SaveFailure,
}

pub struct Notice {
    pub text: &'static str,
    pub expires: Option<Instant>,
    pub severity: Severity,
}
impl Notice {
    fn color(&self) -> Color {
        match self.severity {
            Severity::Info => ACCENT,
            Severity::Success => SUCCESS,
            Severity::Warning => WARNING,
            Severity::Error | Severity::SaveFailure => ERROR,
        }
    }
}
#[derive(Default)]
pub struct State {
    pub field_mode: EntryMode,
    pub last_click: Option<(Instant, axiom_core::Version, axiom_core::Byte)>,
    pub tooltip_visible: bool,
    pub overlay: Option<Overlay>,
    pub focus: Option<Act>,
    restore: Option<Act>,
    pub hover: Option<Act>,
    pub pressed: Option<Act>,
    pub notice: Option<Notice>,
    pending: std::collections::VecDeque<Notice>,
    pub tip: Option<Instant>,
    pub relative: bool,
    pub gallery: bool,
    pub welcome: bool,
    pub outline: Outline,
    pub folder: bool,
    pub drag: Option<(Act, f32, f64)>,
    pub selecting: Option<(Act, axiom_core::Version)>,
}
impl State {
    pub fn open(&mut self, o: Overlay) {
        if self.overlay.is_none() {
            self.restore = self.focus
        }
        self.overlay = Some(o);
        self.pressed = None;
        self.tip = None;
        self.hover = None;
        self.drag = None;
        self.selecting = None;
        self.focus = Some(match o {
            Overlay::Popup(m, ..) => Act::entries(m)[0],
            _ => Cancel,
        });
    }
    pub fn dismiss(&mut self) {
        if self.overlay.take().is_some() {
            self.focus = self.restore.take()
        } else {
            self.focus = None
        }
        self.hover = None;
        self.pressed = None;
        self.tip = None
    }
    pub fn clear_notice(&mut self) {
        self.notice = self.pending.pop_front();
        if self.notice.is_none() && self.focus == Some(Dismiss) {
            self.focus = None
        }
    }
    pub fn notify(&mut self, text: &'static str, severity: Severity) {
        let next = Notice {
            text,
            severity,
            expires: (severity < Severity::Error).then(|| Instant::now() + NOTICE),
        };
        if let Some(current) = &self.notice {
            if current.expires.is_none() {
                if severity < Severity::Error
                    || current.text == text
                    || self.pending.iter().any(|n| n.text == text)
                {
                    return;
                }
                // Keep the highest priority problem visible. Never queue stale successes.
                if severity <= current.severity {
                    if self.pending.len() < 4 {
                        self.pending.push_back(next)
                    }
                    return;
                }
                if self.pending.len() == 4 {
                    self.pending.pop_back();
                }
                if let Some(old) = self.notice.take() {
                    self.pending.push_front(old)
                }
            }
        }
        self.notice = Some(next);
    }
}
pub struct Control {
    pub action: Act,
    pub role: Role,
    pub rect: Rect,
    pub enabled: bool,
    pub label: Cow<'static, str>,
    pub checked: Option<bool>,
}
pub enum Draw {
    Fill(Rect, Color),
    Text {
        row: Rc<Row>,
        x: f32,
        y: f32,
        color: Color,
        clip: Rect,
    },
}
#[derive(Default)]
pub struct Shell {
    pub language: Language,
    pub rtl: bool,
    pub high_contrast: bool,
    // Presentation only. Close and save always consult the live document.
    modified: Option<(
        axiom_core::Version,
        Option<axiom_core::Version>,
        Encoding,
        bool,
    )>,
    pub capture: Option<usize>,
    pub width: u32,
    pub height: u32,
    pub editor: Rect,
    pub scale: f32,
    pub items: Vec<Control>,
    pub draws: Vec<Draw>,
    pub overlay_start: usize,
    pub presented_overlay: Option<Overlay>,
    pub range: Option<std::ops::Range<axiom_core::Byte>>,
    pub head: usize,
    pub blink: bool,
    pub query: String,
    pub composition: String,
    pub field_hit: Option<(Rc<Row>, f32)>,
    pub ime_rect: Option<Rect>,
    pub vertical: f64,
    pub horizontal: f64,
    pub status: String,
    pub progress: Option<String>,
    pub read_percent: Option<u8>,
    cache: HashMap<Type, HashMap<String, Rc<Row>>>,
    number: String,
}
impl Shell {
    /// Reflect control geometry only. Glyphs and document offsets stay logical.
    pub fn orient(&self, r: Rect) -> Rect {
        if self.rtl {
            Rect(self.width as f32 - r.0 - r.2, r.1, r.2, r.3)
        } else {
            r
        }
    }
    pub fn sample_read(&mut self, sample: axiom_workspace::runtime::Progress) -> bool {
        let next = sample
            .total
            .filter(|&n| n > 0 && n >= sample.done)
            .map(|total| (u64::from(sample.done) * 100 / u64::from(total)) as u8);
        let changed = self.read_percent != next;
        self.read_percent = next;
        changed
    }
    pub fn saved(&mut self) {
        self.modified = None
    }
    pub fn resize(&mut self, w: u32, h: u32, z: f32) {
        if z != self.scale {
            self.cache.clear()
        }
        self.width = w;
        self.height = h;
        self.scale = z;
        let top = (HEADER * z).round();
        let left = (54. * z).round();
        self.editor = self.orient(Rect(
            left,
            top,
            (w as f32 - left - (RAIL * z).round()).max(1.),
            (h as f32 - top - ((FOOTER + RAIL) * z).round()).max(1.),
        ))
    }
    pub fn hit(&self, x: f32, y: f32) -> Option<Act> {
        self.items
            .iter()
            .skip(self.overlay_start)
            .rev()
            .find(|i| i.rect.has(x, y))
            .map(|i| i.action)
    }
    pub fn cycle(&self, focus: Option<Act>, reverse: bool) -> Option<Act> {
        let list: Vec<_> = self
            .items
            .iter()
            .skip(self.overlay_start)
            .filter(|i| i.enabled && !matches!(i.action, Horizontal | Vertical))
            .map(|i| i.action)
            .collect();
        if list.is_empty() {
            return None;
        }
        let idx = list.iter().position(|a| Some(*a) == focus);
        Some(
            list[if reverse {
                (idx.unwrap_or(0) + list.len() - 1) % list.len()
            } else {
                idx.map_or(0, |i| (i + 1) % list.len())
            }],
        )
    }
    pub fn tree(&self, state: &State) -> TreeUpdate {
        let mut root = Node::new(
            if matches!(state.overlay, Some(Overlay::Confirm(_) | Overlay::Info)) {
                Role::Dialog
            } else {
                Role::Window
            },
        );
        root.set_label(match state.overlay {
            Some(Overlay::Confirm(_)) => self.language.text(Msg::Confirm),
            Some(Overlay::Info) => self.language.text(Msg::About),
            _ => "AXIOM",
        });
        let mut nodes = vec![];
        let mut focus = NodeId(0);
        for item in self.items.iter().skip(self.overlay_start) {
            let Rect(x, y, w, h) = item.rect;
            let mut n = Node::new(item.role);
            n.set_label(item.label.as_ref());
            n.set_bounds(Bounds {
                x0: x as f64,
                y0: y as f64,
                x1: (x + w) as f64,
                y1: (y + h) as f64,
            });
            let id = node_id(item.action);
            if item.enabled {
                n.add_action(Assist::Focus);
                if !matches!(item.action, Vertical | Horizontal) {
                    n.add_action(Assist::Click);
                }
            } else {
                n.set_disabled()
            }
            if let Some(v) = item.checked {
                n.set_toggled(if v {
                    accesskit::Toggled::True
                } else {
                    accesskit::Toggled::False
                })
            }
            if item.action == Expand {
                n.set_level(1);
                n.set_expanded(state.outline.expanded)
            }
            if let Choose(i) = item.action {
                n.set_level(2);
                n.set_size_of_set(if self.query.is_empty() { 100000 } else { 1 });
                n.set_position_in_set(if self.query.is_empty() { i + 1 } else { 1 });
                n.set_selected(i == state.outline.selected)
            }
            if item.action == Filter {
                if !self.query.is_empty() && component_index(&self.query).is_none() {
                    n.set_invalid(accesskit::Invalid::True);
                    n.set_description(self.language.text(Msg::Hint));
                }
                if state.field_mode == EntryMode::ReadOnly {
                    n.set_read_only()
                }
                n.set_value(self.query.clone())
            }
            if !item.action.shortcut().is_empty() {
                n.set_keyboard_shortcut(item.action.hint())
            }
            if item.action == Act::Editor {
                n.set_description(self.status.clone())
            }
            if Some(item.action) == state.focus.or(Some(Act::Editor)) {
                focus = id
            }
            root.push_child(id);
            nodes.push((id, n));
        }
        if state.overlay.is_none() {
            let mut status = Node::new(Role::Status);
            status.set_label(self.status.clone());
            root.push_child(NodeId(2));
            nodes.push((NodeId(2), status));
            if let Some(msg) = self
                .progress
                .as_deref()
                .or(state.notice.as_ref().map(|n| n.text))
            {
                let mut feedback = Node::new(if self.progress.is_some() {
                    Role::ProgressIndicator
                } else {
                    Role::Alert
                });
                feedback.set_label(msg);
                if self.progress.is_some() {
                    if let Some(n) = self.read_percent {
                        feedback.set_min_numeric_value(0.);
                        feedback.set_max_numeric_value(100.);
                        feedback.set_numeric_value(n.into());
                    }
                }
                let urgent = self.progress.is_none()
                    && state.notice.as_ref().is_some_and(|n| n.expires.is_none());
                feedback.set_live(if urgent {
                    accesskit::Live::Assertive
                } else {
                    accesskit::Live::Polite
                });
                root.push_child(NodeId(3));
                nodes.push((NodeId(3), feedback))
            }
        }
        nodes.push((NodeId(0), root));
        TreeUpdate {
            nodes,
            tree: Some(Tree::new(NodeId(0))),
            focus,
        }
    }
}
pub fn node_id(a: Act) -> NodeId {
    let n = match a {
        Choose(i) => 1000 + i as u64,
        _ => [
            Act::Editor,
            Menu(File),
            Menu(Edit),
            Menu(Selection),
            Menu(View),
            Menu(Help),
            Menu(Context),
            Menu(FieldMode),
            Mode(EntryMode::Editable),
            Mode(EntryMode::ReadOnly),
            Mode(EntryMode::Disabled),
            New,
            Open,
            Folder,
            Save,
            SaveAs,
            Close,
            Quit,
            Undo,
            Redo,
            Copy,
            Cut,
            Paste,
            All,
            Word,
            Line,
            Clear,
            ZoomIn,
            ZoomOut,
            Blink,
            Numbers,
            About,
            Cancel,
            Discard,
            Stop,
            Vertical,
            Horizontal,
            Filter,
            Expand,
            Density(true),
            Density(false),
            Dismiss,
        ]
        .iter()
        .position(|v| *v == a)
        .map_or(0, |i| 10 + i as u64),
    };
    NodeId(n)
}

#[derive(PartialEq, Clone, Copy)]
enum Style {
    Quiet,
    Primary,
    Secondary,
    Danger,
}
struct Builder<'a, 'r, 'd> {
    dirty: bool,
    out: &'a mut Shell,
    layout: &'a mut Layout,
    state: &'a State,
    doc: &'a Document<'r, 'd>,
    loading: bool,
}
impl Builder<'_, '_, '_> {
    fn rect(&mut self, r: Rect, c: Color) {
        self.out.draws.push(Draw::Fill(self.out.orient(r), c))
    }
    fn stroke(&mut self, r: Rect, c: Color) {
        let Rect(x, y, w, h) = r;
        let b = (RULE * self.out.scale).round().max(1.);
        for q in [
            Rect(x, y, w, b),
            Rect(x, y + h - b, w, b),
            Rect(x, y, b, h),
            Rect(x + w - b, y, b, h),
        ] {
            self.rect(q, c)
        }
    }
    fn shaped(&mut self, s: &str, ty: Type) -> Option<Rc<Row>> {
        let key = if s.len() <= 160 {
            s
        } else {
            &s[..s.char_indices().nth(160).map_or(s.len(), |(i, _)| i)]
        };
        let row = if let Some(row) = self.out.cache.get(&ty).and_then(|rows| rows.get(key)) {
            row.clone()
        } else {
            let (size, weight, family) = ty.metrics();
            let f = crate::layout::Font {
                size,
                weight,
                family: family.into(),
                ..Default::default()
            };
            let v = Viewport::new(1, 1, self.out.scale, f).ok()?;
            let row = self.layout.shape(&v, key, Wrap::None, None).ok()?.pop()?;
            let row = Rc::new(row);
            if self.out.cache.values().map(HashMap::len).sum::<usize>() >= 384 {
                self.out.cache.clear()
            }
            self.out
                .cache
                .entry(ty)
                .or_default()
                .insert(key.into(), row.clone());
            row
        };
        Some(row)
    }
    fn text(&mut self, r: Rect, s: &str, ty: Type, color: Color, align: f32) {
        if s.is_empty() || r.2 <= 0. || r.3 <= 0. {
            return;
        }
        let Some(row) = self.shaped(s, ty) else {
            return;
        };
        let r = self.out.orient(r);
        let align = if self.out.rtl { 1. - align } else { align };
        let x = (r.0 + (r.2 - row.width).max(0.) * align).round();
        let y = (r.1 + (r.3 - ty.metrics().0 * self.out.scale * 1.4) * 0.5).round();
        self.out.draws.push(Draw::Text {
            row,
            x,
            y,
            color,
            clip: r,
        })
    }
    fn button(
        &mut self,
        a: Act,
        r: Rect,
        style: Style,
        role: Role,
        custom: Option<Cow<'static, str>>,
    ) {
        let z = self.out.scale;
        let enabled = a.enabled(self.doc, self.loading)
            && !(self.state.welcome && a.requires_document())
            && !(a == Filter && self.state.field_mode == EntryMode::Disabled);
        let label = custom.unwrap_or_else(|| Cow::Borrowed(a.label(self.out.language)));
        let hover = self.state.hover == Some(a);
        let focused = self.state.focus == Some(a);
        let active = matches!(a,Choose(i) if i==self.state.outline.selected)
            || matches!(a,Density(c) if c==self.state.outline.compact);
        let (mut ink, mut bg) = match style {
            Style::Primary => (PAPER, Some(ACCENT)),
            Style::Secondary => (TEXT, Some(RAISED)),
            Style::Quiet => (TEXT, None),
            Style::Danger => (PAPER, Some(ERROR)),
        };
        if !enabled {
            ink = QUIET;
            bg = None
        } else if self.state.pressed == Some(a) {
            bg = Some(PRESSED);
            ink = TEXT
        } else if hover || focused {
            if style != Style::Primary && style != Style::Danger {
                bg = Some(HOVER)
            } else {
                bg = Some(TEXT)
            }
        } else if active {
            bg = Some(SELECT)
        }
        if let Some(c) = bg {
            self.rect(r, c)
        }
        if style == Style::Secondary {
            self.stroke(r, LINE)
        }
        if focused && enabled {
            self.stroke(r.inset(-2. * z), FOCUS)
        }
        if matches!(a, New | Open | Folder) && self.state.welcome && role == Role::Button {
            self.icon(a, r.0 + 17. * z, r.1 + r.3 * 0.5, ink)
        }
        let checked = match a {
            Blink => Some(self.out.blink),
            Numbers => Some(self.state.relative),
            Density(c) => Some(c == self.state.outline.compact),
            Mode(m) => Some(m == self.state.field_mode),
            _ => None,
        };
        let list = matches!(role, Role::MenuItem | Role::TreeItem | Role::ListBoxOption);
        let pad = if matches!(a, Menu(_)) && self.out.language != Language::English {
            4. * z
        } else {
            SPACE[3] * z
        };
        let hint = if role == Role::MenuItem {
            a.hint()
        } else {
            String::new()
        };
        let hint_w = if hint.is_empty() { 0. } else { 92. * z };
        let title = if a == Filter {
            Cow::Borrowed("")
        } else if let Some(on) = checked {
            Cow::Owned(format!("{}  {label}", if on { "✓" } else { "–" }))
        } else {
            Cow::Borrowed(label.as_ref())
        };
        self.text(
            Rect(r.0 + pad, r.1, r.2 - 2. * pad - hint_w, r.3),
            &title,
            Type::Body,
            ink,
            if list { 0. } else { 0.5 },
        );
        self.text(
            Rect(r.0 + r.2 - hint_w - pad, r.1, hint_w, r.3),
            &hint,
            Type::Mono,
            MUTED,
            1.,
        );
        self.out.items.push(Control {
            action: a,
            role,
            rect: self.out.orient(r),
            enabled,
            label,
            checked,
        });
    }
    fn icon(&mut self, a: Act, x: f32, y: f32, ink: Color) {
        let z = self.out.scale;
        let parts: &[[f32; 4]] = match a {
            New => &[[-5., 0., 11., 1.], [0., -5., 1., 11.]],
            Folder => &[
                [-6., -4., 5., 1.],
                [-2., -3., 9., 1.],
                [-6., -4., 1., 9.],
                [6., -3., 1., 8.],
                [-6., 5., 13., 1.],
            ],
            Open => &[
                [-4., -6., 9., 1.],
                [-4., -6., 1., 13.],
                [4., -6., 1., 13.],
                [-4., 6., 9., 1.],
                [-2., -2., 5., 1.],
                [-2., 1., 5., 1.],
            ],
            _ => &[],
        };
        for [l, t, w, h] in parts {
            self.rect(
                Rect(
                    (x + l * z).round(),
                    (y + t * z).round(),
                    (w * z).round().max(1.),
                    (h * z).round().max(1.),
                ),
                ink,
            )
        }
    }
    fn header(&mut self, w: f32, z: f32) {
        let h = self.out.editor.1;
        self.rect(Rect(0., 0., w, h), PANEL);
        self.rect(Rect(0., h - 1., w, 1.), LINE);
        let mut labels = [
            (File, 45.),
            (Edit, 48.),
            (Selection, 80.),
            (View, 51.),
            (Help, 51.),
        ];
        let localized = self.out.language != Language::English;
        if localized && !self.state.gallery {
            for (m, size) in &mut labels {
                if let Some(row) = self.shaped(Menu(*m).label(self.out.language), Type::Body) {
                    *size = (row.width / z).ceil() + 12.;
                }
            }
        }
        let mut x = 78. * z;
        if localized
            && !self.state.gallery
            && x + labels.iter().map(|(_, size)| size * z).sum::<f32>() > w
        {
            x = 0.;
        } else {
            self.text(
                Rect(14. * z, 0., 57. * z, h),
                "AXIOM",
                Type::Brand,
                TEXT,
                0.,
            );
        }
        if self.state.gallery {
            return;
        }
        for (m, size) in labels {
            let width = size * z;
            if x + width > w {
                break;
            }
            self.button(
                Menu(m),
                Rect(x, 4. * z, width, h - 8. * z),
                Style::Quiet,
                Role::Button,
                None,
            );
            x += width;
        }
        if w > x + 128. * z && !self.state.welcome {
            let name = self
                .doc
                .host
                .workspace()
                .get(self.doc.id)
                .ok()
                .and_then(|d| d.path())
                .and_then(|p| p.file_name())
                .map(|s| safe_label(&s.to_string_lossy()));
            let decorated = match (name.as_deref(), self.dirty) {
                (None, true) => Cow::Borrowed(self.out.language.text(Msg::Dirty)),
                (None, false) => Cow::Borrowed(self.out.language.text(Msg::Untitled)),
                (Some(name), true) => Cow::Owned(format!("●  {name}")),
                (Some(name), false) => Cow::Borrowed(name),
            };
            self.text(
                Rect(x + 12. * z, 0., w - x - 28. * z, h),
                &decorated,
                Type::Body,
                if self.dirty { WARNING } else { MUTED },
                1.,
            );
        }
    }
    fn gutter(&mut self, f: &Frame, lines: usize, head: usize, z: f32) -> std::fmt::Result {
        let Rect(left, top, width, h) = self.out.orient(self.out.editor);
        self.rect(Rect(0., top, left, h), PAPER);
        self.rect(Rect(left - 1., top, 1., h), LINE);
        let mut number = std::mem::take(&mut self.out.number);
        for (i, row) in f.rows.iter().enumerate() {
            let line = f.viewport.top().floor() as usize + i;
            let n = if self.state.relative && head != line {
                head.abs_diff(line)
            } else {
                line + 1
            };
            let y = top + row.y;
            let height = f.viewport.height_px();
            if head == line {
                self.rect(Rect(0., y, left - 1., height), RAISED)
            }
            number.clear();
            write!(number, "{n}")?;
            self.text(
                Rect(0., y, left - 10. * z, height),
                &number,
                Type::Mono,
                if head == line { ACCENT } else { QUIET },
                1.,
            )
        }
        self.out.number = number;
        let long =
            f.rows.iter().map(|r| r.row.width).fold(0f32, f32::max) + 2. * f.viewport.margin() + 2.;
        let vh = (h / f.viewport.height_px()) as f64;
        let total = lines as f64;
        let rail = RAIL * z;
        self.rect(Rect(left + width, top, rail, h), PANEL);
        self.rect(Rect(0., top + h, self.out.width as f32, rail), PAPER);
        self.out.vertical = 0.;
        self.out.horizontal = 0.;
        for (a, len, visible, total, offset) in [
            (Vertical, h, vh, total, f.viewport.top()),
            (
                Horizontal,
                width,
                width as f64,
                long as f64,
                f.viewport.left() as f64,
            ),
        ] {
            if visible >= total || len <= MIN_THUMB * z {
                continue;
            }
            let thumb = (len * (visible / total) as f32).max(MIN_THUMB * z);
            if thumb >= len {
                continue;
            }
            let units = (total - visible) / (len - thumb) as f64;
            let start = ((offset / units) as f32).clamp(0., len - thumb);
            let r = if a == Vertical {
                self.out.vertical = units;
                Rect(left + width, top + start, rail, thumb)
            } else {
                self.out.horizontal = units;
                let offset = if self.out.rtl {
                    len - thumb - start
                } else {
                    start
                };
                Rect(left + offset, top + h, thumb, rail)
            };
            self.rect(
                r.inset(2. * z),
                if self.state.hover == Some(a) {
                    ACCENT
                } else {
                    QUIET
                },
            );
            self.out.items.push(Control {
                action: a,
                rect: self.out.orient(r),
                label: a.label(self.out.language).into(),
                role: Role::ScrollBar,
                enabled: !self.loading,
                checked: None,
            })
        }
        Ok(())
    }
    fn welcome(&mut self, w: f32, h: f32, z: f32) {
        self.rect(Rect(0., 0., w, h), PAPER);
        let width = (330. * z).min(w - 24. * z);
        let x = (w - width) * 0.5;
        let y = ((h - 205. * z) * 0.44).max(HEADER * z);
        self.text(Rect(x, y, width, 32. * z), "AXIOM", Type::Title, TEXT, 0.);
        self.text(
            Rect(x, y + 33. * z, width, 22. * z),
            "From First Principles.",
            Type::Body,
            MUTED,
            0.,
        );
        for (i, a) in [New, Open, Folder].into_iter().enumerate() {
            let r = Rect(x, y + (76. + i as f32 * 38.) * z, width, 34. * z);
            self.button(
                a,
                r,
                if i == 0 {
                    Style::Primary
                } else {
                    Style::Secondary
                },
                Role::Button,
                None,
            );
        }
    }
    fn gallery(&mut self, w: f32, h: f32, z: f32) {
        self.rect(Rect(0., 0., w, h), PAPER);
        let x = 24. * z;
        let y = 54. * z;
        let width = (w - x * 2.).min(490. * z);
        self.text(
            Rect(x, y, width, 30. * z),
            self.out.language.text(Msg::Gallery),
            Type::Title,
            TEXT,
            0.,
        );
        let input = Rect(x, y + 40. * z, width - 124. * z, 32. * z);
        let choice = format!(
            "{}   ▾",
            Mode(self.state.field_mode).label(self.out.language)
        );
        self.button(
            Menu(FieldMode),
            Rect(x + width - 116. * z, input.1, 116. * z, input.3),
            Style::Secondary,
            Role::Button,
            Some(Cow::Owned(choice)),
        );
        self.button(Filter, input, Style::Secondary, Role::TextInput, None);
        let active = self.state.focus == Some(Filter);
        let mut shown = self.out.query.clone();
        let mut head = self.out.head;
        let mut selected = self.out.range.clone();
        if active
            && self.state.field_mode == EntryMode::Editable
            && !self.out.composition.is_empty()
        {
            let r = selected.take().map_or(head..head, |r| r.start.0..r.end.0);
            head = r.start + self.out.composition.len();
            shown.replace_range(r, &self.out.composition)
        }
        let box_ = input.inset(6. * z);
        let placeholder = shown.is_empty() && !active;
        let before = self.out.draws.len();
        self.text(
            box_,
            if placeholder {
                self.out.language.text(Msg::Placeholder)
            } else {
                &shown
            },
            Type::Body,
            if placeholder || self.state.field_mode == EntryMode::Disabled {
                QUIET
            } else {
                TEXT
            },
            0.,
        );
        let box_ = self.out.orient(box_);
        if !placeholder && self.out.draws.len() > before && self.out.composition.is_empty() {
            if let Some(Draw::Text { row, x, .. }) = self.out.draws.last() {
                self.out.field_hit = Some((row.clone(), *x));
            }
        }
        if active {
            let mut caret = if self.out.rtl {
                box_.0 + box_.2 - z
            } else {
                box_.0
            };
            if self.out.draws.len() > before {
                if let Some(Draw::Text {
                    row,
                    mut x,
                    y,
                    color,
                    clip,
                }) = self.out.draws.pop()
                {
                    let head = row.x(head).unwrap_or(row.width);
                    x -= (x - box_.0 + head + 2. * z - box_.2).max(0.);
                    if let Some((_, origin)) = &mut self.out.field_hit {
                        *origin = x
                    }
                    caret = x + head;
                    if let Some(r) = selected {
                        for c in &row.cells {
                            if c.range.start < r.end.0 && c.range.end > r.start.0 {
                                let l = (x + c.left()).max(box_.0);
                                let end = (x + c.right()).min(box_.0 + box_.2);
                                if l < end {
                                    self.out
                                        .draws
                                        .push(Draw::Fill(Rect(l, box_.1, end - l, box_.3), SELECT))
                                }
                            }
                        }
                    }
                    self.out.draws.push(Draw::Text {
                        row,
                        x,
                        y,
                        color,
                        clip,
                    });
                }
            }
            let cursor = Rect(caret, box_.1, z, box_.3);
            self.out.ime_rect = Some(cursor);
            self.out.draws.push(Draw::Fill(cursor, FOCUS))
        }
        for (i, (a, role)) in [(Numbers, Role::CheckBox), (Blink, Role::Switch)]
            .into_iter()
            .enumerate()
        {
            self.button(
                a,
                Rect(
                    x + i as f32 * width * 0.5,
                    y + 80. * z,
                    width * 0.5,
                    30. * z,
                ),
                Style::Quiet,
                role,
                None,
            )
        }
        for (i, a) in [Density(false), Density(true)].into_iter().enumerate() {
            self.button(
                a,
                Rect(
                    x + i as f32 * width * 0.5,
                    y + 116. * z,
                    width * 0.5,
                    30. * z,
                ),
                Style::Quiet,
                Role::RadioButton,
                None,
            )
        }
        self.button(
            Expand,
            Rect(x, y + 154. * z, width, 30. * z),
            Style::Quiet,
            Role::TreeItem,
            Some(Cow::Owned(format!(
                "{}   {}",
                if self.state.outline.expanded {
                    "−"
                } else {
                    "+"
                },
                self.out.language.text(Msg::Expand)
            ))),
        );
        if self.state.outline.expanded {
            let pitch = if self.state.outline.compact { 24. } else { 30. };
            let value = &self.out.query;
            let matches = if value.is_empty() {
                self.state.outline.visible(100000)
            } else if let Some(i) = component_index(value) {
                i..i + 1
            } else {
                self.text(
                    Rect(x, y + 186. * z, width, 30. * z),
                    self.out.language.text(Msg::Hint),
                    Type::Body,
                    WARNING,
                    0.,
                );
                0..0
            };
            for (j, i) in matches.enumerate() {
                let label = format!("{} {}", self.out.language.text(Msg::Component), i + 1);
                self.button(
                    Choose(i),
                    Rect(
                        x + 18. * z,
                        y + (186. + pitch * j as f32) * z,
                        width - 18. * z,
                        pitch * z,
                    ),
                    Style::Quiet,
                    Role::TreeItem,
                    Some(Cow::Owned(label)),
                )
            }
        }
    }
    fn overlay(&mut self, w: f32, h: f32, z: f32) {
        let Some(o) = self.state.overlay else { return };
        self.out.overlay_start = self.out.items.len();
        match o {
            Overlay::Popup(m, x, y) => {
                let list = Act::entries(m);
                let row = (ITEM * z).min((h - 12. * z) / list.len() as f32);
                let width = if self.out.language == Language::English {
                    264.
                } else {
                    326.
                };
                let r = Rect(x, y, width * z, row * list.len() as f32 + 10. * z).place(w, h);
                self.rect(r, RAISED);
                self.stroke(r, LINE);
                for (i, a) in list.iter().copied().enumerate() {
                    let item = Rect(
                        r.0 + 5. * z,
                        r.1 + 5. * z + row * i as f32,
                        r.2 - 10. * z,
                        row,
                    );
                    if matches!(a, Save | Cut | Quit | All) && i > 0 {
                        self.rect(Rect(item.0, item.1, item.2, 1.), LINE)
                    }
                    let title = a
                        .command()
                        .and_then(|id| {
                            self.doc
                                .host
                                .workspace()
                                .get(self.doc.id)
                                .ok()?
                                .history()
                                .view(ViewId(1))
                                .ok()?
                                .definition(id)
                                .ok()
                        })
                        .map(|d| d.title);
                    let name = if self.out.language == Language::English
                        && matches!(a, Undo | Redo | Word | Line | All | Clear)
                    {
                        title
                    } else {
                        None
                    };
                    self.button(
                        a,
                        item,
                        Style::Quiet,
                        Role::MenuItem,
                        name.map(Cow::Borrowed),
                    );
                }
            }
            Overlay::Confirm(_) | Overlay::Info => {
                let info = matches!(o, Overlay::Info);
                let width = (428. * z).min(w - 12. * z);
                let height = 154. * z;
                let x = (w - width) * 0.5;
                let y = (h - height) * 0.5;
                self.rect(Rect(0., 0., w, h), [0, 0, 0, 125]);
                let r = Rect(x, y, width, height);
                self.rect(r, RAISED);
                self.stroke(r, QUIET);
                self.text(
                    Rect(x + 16. * z, y + 14. * z, width - 32. * z, 36. * z),
                    if info {
                        "AXIOM"
                    } else {
                        self.out.language.text(Msg::Confirm)
                    },
                    Type::Title,
                    TEXT,
                    0.,
                );
                self.text(
                    Rect(x + 16. * z, y + 54. * z, width - 32. * z, 24. * z),
                    if info {
                        self.out.language.text(Msg::InfoDetail)
                    } else {
                        self.out.language.text(Msg::DiscardDetail)
                    },
                    Type::Body,
                    MUTED,
                    0.,
                );
                let actions: &[Act] = if info {
                    &[Cancel]
                } else {
                    &[Discard, Cancel, Save]
                };
                let mut right = x + width - 14. * z;
                for a in actions.iter().rev() {
                    let len = if self.out.language != Language::English {
                        (width - 48. * z) / 3.
                    } else if *a == Discard {
                        140. * z
                    } else {
                        80. * z
                    };
                    right -= len;
                    self.button(
                        *a,
                        Rect(right, y + 103. * z, len, 34. * z),
                        match a {
                            Discard => Style::Danger,
                            Save => Style::Primary,
                            _ => Style::Secondary,
                        },
                        Role::Button,
                        if info {
                            Some(Cow::Borrowed(self.out.language.text(Msg::CloseDialog)))
                        } else {
                            None
                        },
                    );
                    right -= 10. * z;
                }
            }
        }
    }
}

pub(crate) fn component_index(value: &str) -> Option<usize> {
    value
        .trim()
        .parse::<usize>()
        .ok()
        .filter(|n| (1..=100000).contains(n))
        .map(|n| n - 1)
}
fn safe_label(name: &str) -> String {
    name.chars()
        .take(96)
        .map(|c| {
            if c.is_control()
                || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'|'\u{200e}'|'\u{200f}')
            {
                '\u{fffd}'
            } else {
                c
            }
        })
        .collect()
}
impl Shell {
    pub fn build(
        &mut self,
        layout: &mut Layout,
        state: &State,
        e: &Document<'_, '_>,
        f: &Frame,
        loading: bool,
    ) -> crate::Result<()> {
        self.draws.clear();
        self.field_hit = None;
        self.ime_rect = None;
        self.items.clear();
        self.overlay_start = 0;
        self.presented_overlay = state.overlay;
        let (w, h, z) = (self.width as f32, self.height as f32, self.scale);
        let (s, set) = e.state()?;
        let pos = s.scalar_position(set.primary().selection.head.byte)?;
        let enc = match e.host.workspace().get(e.id)?.encoding() {
            Encoding::Utf8 => "UTF-8",
            Encoding::Bom => "UTF-8 BOM",
            Encoding::Little | Encoding::RawLittle => "UTF-16 LE",
            _ => "UTF-16 BE",
        };
        let d = e.host.workspace().get(e.id)?;
        let saved = d.saved().map(|s| s.version());
        let modified = match self.modified {
            Some((current, base, encoding, value))
                if current == s.version() && base == saved && encoding == d.encoding() =>
            {
                value
            }
            _ => {
                let modified = e.dirty();
                self.modified = Some((s.version(), saved, d.encoding(), modified));
                modified
            }
        };
        let dirty = modified && !state.welcome;
        let count = set.cursors().len();
        self.status.clear();
        let compact = w < 510. * z;
        let state_label = if e.host.busy() {
            self.language.text(Msg::Saving)
        } else if dirty {
            self.language.text(Msg::Modified)
        } else if d.path().is_none() {
            self.language.text(Msg::Untitled)
        } else if compact {
            enc
        } else {
            self.language.text(Msg::Saved)
        };
        if let Some(progress) = &self.progress {
            self.status.push_str(progress)
        } else if state.welcome {
            self.status.push_str(self.language.text(Msg::Ready))
        } else if state.gallery {
            self.status.push_str(self.language.text(Msg::Gallery))
        } else if compact {
            write!(
                self.status,
                "{}:{}  ·  {state_label}",
                pos.line.0 + 1,
                pos.column.0 + 1
            )?;
        } else {
            write!(
                self.status,
                "{} {}   {} {}   ·   ",
                self.language.text(Msg::Row),
                pos.line.0 + 1,
                self.language.text(Msg::Col),
                pos.column.0 + 1
            )?;
            if count == 1 {
                self.status.push_str(enc)
            } else {
                write!(self.status, "{count} {}", self.language.cursors(count))?
            }
            write!(self.status, "   ·   {state_label}")?;
        }

        let mut b = Builder {
            out: self,
            layout,
            state,
            doc: e,
            dirty,
            loading,
        };
        if state.gallery {
            b.gallery(w, h, z)
        } else if state.welcome {
            b.welcome(w, h, z)
        } else {
            b.out.items.push(Control {
                action: Act::Editor,
                role: Role::MultilineTextInput,
                rect: b.out.editor,
                label: b.out.language.text(Msg::Editor).into(),
                enabled: !loading,
                checked: None,
            });
            b.gutter(f, s.line_count(), pos.line.0, z)?
        }
        b.header(w, z);
        let y = h - FOOTER * z;
        b.rect(Rect(0., y, w, h - y), PANEL);
        b.rect(Rect(0., y, w, 1.), LINE);
        let label = if state.folder {
            b.out.language.text(Msg::Restricted)
        } else {
            b.out.language.text(Msg::Local)
        };
        b.text(
            Rect(12. * z, y, 125. * z, h - y),
            label,
            Type::Small,
            if state.folder { WARNING } else { MUTED },
            0.,
        );
        let status = std::mem::take(&mut b.out.status);
        b.text(
            Rect(145. * z, y, w - 157. * z, h - y),
            &status,
            Type::Mono,
            MUTED,
            1.,
        );
        b.out.status = status;
        if let Some((msg, color, a)) =
            b.out
                .progress
                .clone()
                .map(|m| (m, ACCENT, Stop))
                .or_else(|| {
                    state
                        .notice
                        .as_ref()
                        .map(|n| (n.text.to_owned(), n.color(), Dismiss))
                })
        {
            let width = (450. * z).min(w - 16. * z);
            let r = Rect(w - width - 8. * z, y - 50. * z, width, 40. * z);
            b.rect(r, RAISED);
            b.stroke(r, LINE);
            if let Some(n) = b.out.read_percent.filter(|_| a == Stop) {
                b.rect(
                    Rect(r.0, r.1 + r.3 - 2. * z, r.2 * f32::from(n) / 100., 2. * z),
                    ACCENT,
                );
            }
            b.text(
                Rect(r.0 + 8. * z, r.1, r.2 - 116. * z, r.3),
                &msg,
                Type::Small,
                color,
                0.,
            );
            b.button(
                a,
                Rect(r.0 + r.2 - 102. * z, r.1 + 4. * z, 98. * z, 32. * z),
                Style::Quiet,
                Role::Button,
                None,
            )
        }
        b.overlay(w, h, z);
        if let Some(action) = state
            .hover
            .filter(|_| state.tip.is_some_and(|t| t <= Instant::now()))
        {
            if let Some(r) = b
                .out
                .items
                .iter()
                .find(|i| i.action == action && matches!(i.role, Role::Button))
                .map(|i| b.out.orient(i.rect))
            {
                let msg = format!("{}  {}", action.label(b.out.language), action.hint());
                let tip = Rect(r.0, r.1 + r.3 + 4. * z, 178. * z, 26. * z).place(w, h);
                b.rect(tip, RAISED);
                b.stroke(tip, LINE);
                b.text(tip, &msg, Type::Small, TEXT, 0.5)
            }
        }
        Ok(())
    }
}
