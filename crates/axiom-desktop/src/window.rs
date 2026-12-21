//! Native event-loop owner. Only dirty views, OS damage and due timers request frames.
use crate::ui::locale::Msg;
use crate::{
    Result,
    editor::Editor,
    gpu::{Fault, Gpu, Options, valid_size},
    layout::{Frame, Layout, Viewport},
    probe::Run,
    scene::{Caret, Paint},
};
use cosmic_text::Wrap;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::{PhysicalPosition, PhysicalSize},
    event::{ElementState, Ime, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow},
    keyboard::{Key, ModifiersState, NamedKey},
    window::{Window, WindowId},
};

use crate::{
    actions::{Field, Loading},
    tokens::BLINK,
    ui::{Act, Overlay, Severity, Shell, State},
};
use axiom_core::command::Source;
/// Preserve text, AltGr, dead keys and ASCII layout shortcuts. When the active
/// layout produces a non-Latin letter, resolve only known Ctrl/Cmd shortcuts.
pub(crate) fn shortcut_key(
    key: Key,
    physical: winit::keyboard::PhysicalKey,
    mods: ModifiersState,
) -> Key {
    use winit::keyboard::{KeyCode::*, PhysicalKey};
    let command = if cfg!(target_os = "macos") {
        mods.super_key()
    } else {
        mods.control_key()
    };
    if !command
        || mods.alt_key()
        || !matches!(&key, Key::Character(s) if !s.is_ascii() && s.chars().count()==1 && s.chars().all(char::is_alphabetic))
    {
        return key;
    }
    let PhysicalKey::Code(code) = physical else {
        return key;
    };
    let letter = match code {
        KeyA => "a",
        KeyC => "c",
        KeyN => "n",
        KeyO => "o",
        KeyQ => "q",
        KeyS => "s",
        KeyV => "v",
        KeyW => "w",
        KeyX => "x",
        KeyY => "y",
        KeyZ => "z",
        _ => return key,
    };
    Key::Character(letter.into())
}
#[derive(Default)]
struct Schedule {
    pending: bool,
    startup_wake: Option<Instant>,
    startup_retries: u8,
    occluded: bool,
    suspended: bool,
    invalid_size: bool,
    failures: u8,
    retry: Option<Instant>,
    paused: bool,
}
impl Schedule {
    fn fail(&mut self, now: Instant, e: Fault) -> bool {
        self.failures = self.failures.saturating_add(1);
        self.paused =
            self.failures >= 4 || matches!(e, Fault::Budget | Fault::Layout | Fault::Shader);
        self.retry = (!self.paused).then(|| now + Duration::from_millis(50 << self.failures));
        !matches!(
            e,
            Fault::Timeout | Fault::Resize | Fault::Layout | Fault::Budget
        )
    }
    fn ready(&self) -> bool {
        !self.occluded
            && !self.suspended
            && !self.invalid_size
            && !self.paused
            && self.retry.is_none()
    }
    fn restart(&mut self) {
        self.pending = false;
        self.startup_wake = None;
        self.startup_retries = 0;
        self.failures = 0;
        self.paused = false;
        self.retry = None;
    }
    // Redraw requests can be coalesced during window creation. A pending bit
    // alone is not evidence that the event loop will deliver another frame.
    fn first_frame_wake(&mut self, now: Instant, waiting: bool) -> Option<Instant> {
        if !waiting || !self.ready() || self.startup_retries >= 3 {
            self.startup_wake = None;
            return None;
        }
        if self.startup_wake.is_some_and(|t| t <= now) {
            self.pending = false;
            self.startup_retries += 1;
            self.startup_wake = None;
            if self.startup_retries == 3 {
                return None;
            }
        }
        Some(
            *self
                .startup_wake
                .get_or_insert(now + Duration::from_millis(250 << self.startup_retries)),
        )
    }
}
pub struct App<'a, 'r> {
    pub editor: Editor<'a, 'r>,
    pub layout: Layout,
    pub view: Viewport,
    pub frame: Option<Frame>,
    pub gpu: Option<Gpu>,
    pub bootstrap: Option<axiom_workspace::runtime::Handle<wgpu::Instance>>,
    prepared: Option<wgpu::Instance>,
    pub window: Option<Arc<Window>>,
    pub run: Run,
    pub failed: bool,
    options: Options,
    schedule: Schedule,
    focus: bool,
    blink: bool,
    next: Instant,
    pub(crate) steady: bool,
    pub ui: State,
    pub shell: Shell,
    pub proxy: Option<winit::event_loop::EventLoopProxy<accesskit_winit::Event>>,
    adapter: Option<accesskit_winit::Adapter>,
    pub(crate) clipboard: Option<arboard::Clipboard>,
    pub(crate) loading: Option<Loading>,
    pub(crate) after_save: Option<(Act, Source)>,
    pub(crate) quit: bool,
    pub field: Option<Field<'r>>,
    pub(crate) preedit: String,
    pub(crate) mods: ModifiersState,
    pub(crate) pointer: Option<(f32, f32)>,
    follow: bool,
    caret: Caret,
}
impl<'a, 'r> App<'a, 'r> {
    pub fn new(
        editor: Editor<'a, 'r>,
        layout: Layout,
        view: Viewport,
        options: Options,
        steady: bool,
        run: Run,
    ) -> Self {
        Self {
            editor,
            layout,
            view,
            frame: None,
            gpu: None,
            bootstrap: None,
            prepared: None,
            window: None,
            run,
            failed: false,
            options,
            schedule: Schedule::default(),
            focus: false,
            blink: true,
            next: Instant::now() + BLINK,
            steady,
            ui: State::default(),
            shell: Shell::default(),
            proxy: None,
            adapter: None,
            clipboard: None,
            loading: None,
            after_save: None,
            quit: false,
            field: None,
            preedit: String::new(),
            mods: ModifiersState::empty(),
            pointer: None,
            follow: true,
            caret: Caret::Bar,
        }
    }
    pub fn request(&mut self) {
        if !self.schedule.pending && self.schedule.ready() {
            if let Some(w) = &self.window {
                self.schedule.pending = true;
                w.request_redraw()
            }
        }
    }
    fn status(&self, note: &str) {
        if let Some(w) = &self.window {
            let dirty = if self.editor.dirty() {
                self.shell.language.text(Msg::Unsaved)
            } else {
                ""
            };
            w.set_title(&format!("AXIOM{dirty}  {note}"));
        }
    }
    pub(crate) fn resize(&mut self, size: PhysicalSize<u32>, scale: f64) {
        self.schedule.pending = false;
        self.schedule.invalid_size = true;
        self.ui.selecting = None;
        if size.width == 0 || size.height == 0 {
            return;
        }
        self.shell.resize(size.width, size.height, scale as f32);
        self.ui.pressed = None;
        self.ui.drag = None;
        self.shell.items.clear();
        if !valid_size(size.width, size.height)
            || self
                .view
                .resize(
                    self.shell.editor.2 as u32,
                    self.shell.editor.3 as u32,
                    scale as f32,
                    self.view.font.clone(),
                )
                .is_err()
        {
            self.status(self.shell.language.text(Msg::Viewport));
            return;
        }
        self.schedule.invalid_size = false;
        self.follow = false;
        self.request()
    }
    pub(crate) fn changed(&mut self) {
        self.follow = true;
        self.blink = true;
        self.next = Instant::now() + BLINK;
        self.status(if self.editor.host.busy() {
            self.shell.language.text(Msg::Saving)
        } else {
            ""
        });
        self.request()
    }
    pub fn click(&mut self, x: f32, y: f32, add: bool) -> Result<()> {
        if !self.schedule.ready() {
            return Err("presentation unavailable".into());
        }
        let s = self.editor.state()?.0;
        let at = self
            .frame
            .as_ref()
            .ok_or("no frame")?
            .hit(s, &self.view, x, y)
            .map_err(|_| "unavailable position")?;
        self.editor.point(at, add)?;
        self.changed();
        Ok(())
    }
    pub fn scroll(&mut self, x: f64, y: f64) -> Result<()> {
        let before = self.view.clone();
        self.view.scroll(x, y, self.editor.state()?.0.line_count());
        if self.view != before {
            self.follow = false;
            self.request()
        }
        Ok(())
    }
    pub(crate) fn ime(&mut self, event: Ime) -> Result<()> {
        self.ui.selecting = None;
        self.preedit.clear();
        self.request();
        if self.loading.is_some() || self.ui.overlay.is_some() {
            return Ok(());
        }
        if self.ui.focus == Some(Act::Filter) {
            if self.ui.field_mode != crate::ui::EntryMode::Editable {
                return Ok(());
            }
            match event {
                Ime::Commit(s) => self.filter("editor.text.insert", Some(&s))?,
                Ime::Preedit(s, _) if s.len() <= 256 => self.preedit = s,
                _ => {}
            }
            return Ok(());
        }
        if self.ui.focus.is_some() || self.ui.gallery || self.ui.welcome {
            return Ok(());
        }
        match event {
            Ime::Commit(s) if !s.is_empty() => {
                self.editor.insert(&s)?;
                self.changed()
            }
            Ime::Preedit(s, _) if s.len() <= 4096 => self.preedit = s,
            _ => {}
        }
        Ok(())
    }
    pub fn key(&mut self, key: Key, text: Option<&str>, mods: ModifiersState) -> Result<()> {
        use NamedKey::*;
        if !self.preedit.is_empty() {
            return Ok(());
        }
        let shift = mods.shift_key();
        let command = if cfg!(target_os = "macos") {
            mods.super_key()
        } else {
            mods.control_key() && !mods.alt_key()
        };
        let id = match key.as_ref() {
            Key::Named(F5) => {
                self.gpu = None;
                self.schedule.restart();
                self.request();
                return Ok(());
            }
            Key::Named(F6) => {
                self.caret = match self.caret {
                    Caret::Bar => Caret::Block,
                    Caret::Block => Caret::Underline,
                    Caret::Underline => Caret::Bar,
                };
                self.request();
                return Ok(());
            }
            Key::Character(s) if command => match s.to_ascii_lowercase().as_str() {
                "s" => "document.save",
                "z" if !shift => "editor.history.undo",
                "y" | "z" => "editor.history.redo",
                "a" => "editor.selection.select_all",
                "+" | "=" | "-" => {
                    let mut f = self.view.font.clone();
                    f.size += if s == "-" { -1. } else { 1. };
                    self.view
                        .resize(self.view.width, self.view.height, self.view.scale, f)
                        .map_err(|_| "font size limit")?;
                    self.changed();
                    return Ok(());
                }
                _ => return Ok(()),
            },
            Key::Named(ArrowLeft) if shift => "editor.selection.left",
            Key::Named(ArrowRight) if shift => "editor.selection.right",
            Key::Named(ArrowUp) if shift => "editor.selection.up",
            Key::Named(ArrowDown) if shift => "editor.selection.down",
            Key::Named(ArrowLeft) => "editor.cursor.left",
            Key::Named(ArrowRight) => "editor.cursor.right",
            Key::Named(ArrowUp) => "editor.cursor.up",
            Key::Named(ArrowDown) => "editor.cursor.down",
            Key::Named(Home) => "editor.cursor.line_start",
            Key::Named(End) => "editor.cursor.line_end",
            Key::Named(Backspace) => "editor.text.delete_backward",
            Key::Named(Delete) => "editor.text.delete_forward",
            Key::Named(Tab) => "editor.text.tab",
            Key::Named(Enter) => "editor.text.newline",
            Key::Named(Escape) => "editor.multicursor.clear",
            _ => {
                if let Some(t) = text.filter(|t| {
                    !command
                        && !mods.super_key()
                        && !t.is_empty()
                        && !t.chars().any(char::is_control)
                }) {
                    self.editor.insert(t)?;
                    self.changed()
                }
                return Ok(());
            }
        };
        self.editor.key(id)?;
        self.changed();
        Ok(())
    }
    fn present(&mut self) -> std::result::Result<(), Fault> {
        let w = self.window.as_ref().ok_or(Fault::Surface)?;
        if self.gpu.is_none() {
            let t = Instant::now();
            self.gpu = Some(Gpu::open(w.clone(), self.options, self.prepared.take())?);
            eprintln!("gpu_init_us={}", t.elapsed().as_micros());
        }
        let t = Instant::now();
        let (s, set) = self.editor.state().map_err(|_| Fault::Layout)?;
        let mut misses = 0;
        let head = set.primary().selection.head.byte;
        let reuse = self.frame.as_ref().is_some_and(|frame| {
            frame.version == s.version()
                && frame.viewport == self.view
                && (!self.follow
                    || frame.point(head).is_some_and(|(x, y)| {
                        x >= self.view.margin()
                            && x + 2. <= self.view.width as f32 - self.view.margin()
                            && y >= 0.
                            && y + self.view.height_px() <= self.view.height as f32
                    }))
        });
        if !reuse {
            let f = self
                .layout
                .prepare(s, set, &mut self.view, self.follow)
                .map_err(|_| Fault::Layout)?;
            misses = f.misses;
            self.frame = Some(f);
        }
        self.follow = false;
        let frame = self.frame.as_ref().ok_or(Fault::Layout)?;
        if self.ui.focus.is_none() && !self.ui.gallery && !self.ui.welcome {
            if let Some((x, y)) = frame.point(set.primary().selection.head.byte) {
                w.set_ime_cursor_area(
                    PhysicalPosition::new(
                        (x + self.shell.editor.0) as i32,
                        (y + self.shell.editor.1) as i32,
                    ),
                    PhysicalSize::new(2u32, self.view.height_px() as u32),
                );
            }
        }
        let preedit = if self.ui.focus.is_some() || self.preedit.is_empty() {
            None
        } else {
            self.layout
                .shape(&self.view, &self.preedit, Wrap::None, None)
                .map_err(|_| Fault::Layout)?
                .pop()
        };
        let paint = Paint {
            set,
            focus: (self.focus || self.run.active())
                && self.ui.focus.is_none()
                && !self.ui.welcome
                && !self.ui.gallery,
            blink: self.blink,
            caret: self.caret,
            decorations: &[],
            preedit: preedit.as_ref(),
        };
        self.shell.composition = if self.ui.focus == Some(Act::Filter) {
            self.preedit.clone()
        } else {
            String::new()
        };
        self.shell.blink = !self.steady;
        self.shell.capture = self.run.capture_step(self.options.capture);
        let ui_start = Instant::now();
        self.shell
            .build(
                &mut self.layout,
                &self.ui,
                &self.editor,
                frame,
                self.loading.is_some(),
            )
            .map_err(|_| Fault::Layout)?;
        if let Some(crate::ui::Rect(x, y, width, height)) = self.shell.ime_rect {
            w.set_ime_cursor_area(
                PhysicalPosition::new(x as i32, y as i32),
                PhysicalSize::new(width.ceil() as u32, height.ceil() as u32),
            );
        }
        if self.run.active() && self.run.ui_times.len() < 256 {
            self.run.ui_times.push(ui_start.elapsed().as_nanos() as u64)
        }
        let layout = t.elapsed();
        let m = self.gpu.as_mut().ok_or(Fault::Device)?.draw(
            w,
            &mut self.layout,
            frame,
            &paint,
            &self.shell,
        )?;
        if let Some(a) = &mut self.adapter {
            a.update_if_active(|| self.shell.accessible(&self.ui, frame, s, set))
        }
        self.run
            .sample(t, layout, m, frame.rows.len(), misses, self.editor.start);
        Ok(())
    }
    fn draw(&mut self, el: &ActiveEventLoop) {
        self.schedule.pending = false;
        if self.bootstrap.is_some() || !self.schedule.ready() {
            return;
        }
        if let Err(e) = self.present() {
            eprintln!("graphics failure {e:?}");
            // A prepared frame may not have reached the surface.
            let first = !self.run.has_presented();
            self.frame = None;
            self.shell.items.clear();
            if self.schedule.fail(Instant::now(), e) {
                self.gpu = None
            }
            if self.run.expect_loss && e == Fault::Device {
                self.run.expect_loss = false;
                return;
            }
            self.status(self.shell.language.text(Msg::Graphics));
            if self.run.active() || !self.editor.dirty() && self.schedule.paused && first {
                self.failed = true;
                el.exit()
            }
            return;
        }
        if self.schedule.failures != 0 {
            self.status("");
            self.schedule.failures = 0;
        }
        if self.run.active() {
            if let Err(e) = self.advance(el) {
                eprintln!("probe failed {e}");
                self.failed = true;
                el.exit()
            }
        }
    }
    fn event(&mut self, el: &ActiveEventLoop, event: WindowEvent) -> Result<()> {
        match event {
            WindowEvent::CloseRequested => {
                if self.loading.is_some() {
                    self.activate(Act::Stop, Source::Keyboard)?
                } else if self.editor.host.busy() {
                    self.status(self.shell.language.text(Msg::Waiting))
                } else if !matches!(self.ui.overlay, Some(Overlay::Confirm(_))) {
                    self.activate(Act::Quit, Source::Keyboard)?
                }
            }
            WindowEvent::Focused(f) => {
                self.ui.selecting = None;
                self.ui.drag = None;
                self.ui.pressed = None;
                self.ui.tip = None;
                self.ui.hover = None;
                if !f && matches!(self.ui.overlay, Some(Overlay::Popup(..))) {
                    self.ui.dismiss()
                }
                self.focus = f;
                self.preedit.clear();
                self.mods = ModifiersState::empty();
                self.blink = true;
                self.next = Instant::now() + BLINK;
                self.request()
            }
            WindowEvent::Occluded(hidden) => {
                self.ui.selecting = None;
                self.schedule.occluded = hidden;
                self.schedule.pending = false;
                if !hidden {
                    self.request()
                }
            }
            WindowEvent::Resized(size) => {
                if let Some(w) = &self.window {
                    self.resize(size, w.scale_factor())
                }
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                if let Some(w) = &self.window {
                    self.resize(w.inner_size(), scale_factor)
                }
            }
            WindowEvent::RedrawRequested => self.draw(el),
            _ if self.run.active() || self.bootstrap.is_some() || self.quit => {}
            WindowEvent::ModifiersChanged(m) => self.mods = m.state(),
            WindowEvent::Ime(e) => self.ime(e)?,
            WindowEvent::KeyboardInput {
                event: k,
                is_synthetic: false,
                ..
            } if k.state == ElementState::Pressed => self.route(
                shortcut_key(k.logical_key, k.physical_key, self.mods),
                k.text.as_deref(),
            )?,
            WindowEvent::CursorMoved { position, .. } => {
                if !self.schedule.ready() {
                    self.ui.selecting = None;
                }
                self.motion(position.x as f32, position.y as f32)?
            }
            WindowEvent::CursorLeft { .. } => {
                self.ui.selecting = None;
                self.pointer = None;
                self.ui.hover = None;
                self.ui.tip = None;
                self.ui.pressed = None;
                self.ui.drag = None;
                self.request()
            }
            WindowEvent::MouseInput { state, button, .. }
                if self.preedit.is_empty() && self.schedule.ready() =>
            {
                self.pointer_event(
                    button == MouseButton::Right,
                    button == MouseButton::Left,
                    state == ElementState::Pressed,
                )?
            }
            WindowEvent::MouseWheel { delta, .. }
                if self.ui.overlay.is_none() && !self.ui.welcome && self.loading.is_none() =>
            {
                let (x, y) = match delta {
                    MouseScrollDelta::LineDelta(a, b) => {
                        let d = 3. * self.view.height_px() as f64;
                        (-d * a as f64, -d * b as f64)
                    }
                    MouseScrollDelta::PixelDelta(p) => (-p.x, -p.y),
                };
                if self.ui.gallery {
                    self.outline(if y > 0. { 1 } else { -1 })
                } else if self.mods.shift_key() {
                    self.scroll(x + y, 0.)?
                } else {
                    self.scroll(x, y)?
                }
            }
            _ => {}
        }
        Ok(())
    }
}
impl ApplicationHandler<accesskit_winit::Event> for App<'_, '_> {
    fn user_event(&mut self, _: &ActiveEventLoop, event: accesskit_winit::Event) {
        if self.run.active()
            || self
                .window
                .as_ref()
                .is_none_or(|w| w.id() != event.window_id)
        {
            return;
        }
        match event.window_event {
            accesskit_winit::WindowEvent::InitialTreeRequested => self.request(),
            accesskit_winit::WindowEvent::ActionRequested(req)
                if self.schedule.ready() && self.assist(req.target, req.action).is_err() =>
            {
                self.ui
                    .notify(self.shell.language.text(Msg::Unavailable), Severity::Error);
                self.request()
            }
            _ => {}
        }
    }
    fn resumed(&mut self, el: &ActiveEventLoop) {
        self.schedule.suspended = false;
        if self.window.is_none() {
            let attrs = Window::default_attributes()
                .with_title("AXIOM")
                .with_visible(false);
            let attrs = if self.run.active() {
                attrs.with_inner_size(PhysicalSize::new(960, 640))
            } else {
                attrs
                    .with_min_inner_size(winit::dpi::LogicalSize::new(
                        390.,
                        if self.ui.gallery { 480. } else { 265. },
                    ))
                    .with_inner_size(winit::dpi::LogicalSize::new(920., 620.))
            };
            let Ok(w) = el.create_window(attrs) else {
                self.failed = true;
                el.exit();
                return;
            };
            eprintln!(
                "window_ready_us={} scale={} monitor_millihz={:?}",
                self.editor.start.elapsed().as_micros(),
                w.scale_factor(),
                w.current_monitor()
                    .and_then(|m| m.refresh_rate_millihertz())
            );
            if let Some(p) = &self.proxy {
                self.adapter = Some(accesskit_winit::Adapter::with_event_loop_proxy(
                    el,
                    &w,
                    p.clone(),
                ))
            }
            w.set_visible(true);
            w.set_ime_allowed(true);
            self.window = Some(Arc::new(w));
        }
        if let Some(w) = &self.window {
            self.resize(w.inner_size(), w.scale_factor())
        }
    }
    fn suspended(&mut self, _: &ActiveEventLoop) {
        self.gpu = None;
        self.schedule.suspended = true;
        self.schedule.pending = false;
    }
    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if self.window.as_ref().is_some_and(|w| w.id() == id) {
            if let (Some(adapter), Some(w)) = (&mut self.adapter, &self.window) {
                adapter.process_event(w, &event)
            }
            if let Err(e) = self.event(el, event) {
                if self.run.active() {
                    eprintln!("probe event error {e}");
                    self.failed = true;
                    el.exit()
                }
                self.ui
                    .notify(self.shell.language.text(Msg::Blocked), Severity::Error);
                self.request()
            }
        }
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let now = Instant::now();
        if self.quit && !self.editor.host.busy() {
            el.exit();
            return;
        }
        let mut wake = None;
        if self.loading.is_some() {
            if (!self.run.active() || self.shell.items.iter().any(|i| i.action == Act::Stop))
                && self.poll_load().is_err()
            {
                self.ui
                    .notify(self.shell.language.text(Msg::OpenFailed), Severity::Error);
                self.request()
            }
            if self.loading.is_some() {
                wake = Some(now + Duration::from_millis(20))
            }
        }
        if self
            .ui
            .notice
            .as_ref()
            .and_then(|n| n.expires)
            .is_some_and(|t| t <= now)
        {
            self.ui.clear_notice();
            self.request()
        }
        if self.ui.tip.is_some_and(|t| t <= now) && !self.ui.tooltip_visible {
            self.ui.tooltip_visible = true;
            self.request()
        }
        for t in [
            self.ui.notice.as_ref().and_then(|n| n.expires),
            self.ui.tip.filter(|t| *t > now),
        ]
        .into_iter()
        .flatten()
        {
            wake = Some(wake.map_or(t, |d| d.min(t)))
        }
        if self.run.active() {
            let deadline = self.editor.start + Duration::from_secs(60);
            if now >= deadline {
                self.failed = true;
                eprintln!(
                    "probe deadline expired presented={} ready={} pending={} retries={}",
                    self.run.has_presented(),
                    self.schedule.ready(),
                    self.schedule.pending,
                    self.schedule.startup_retries
                );
                el.exit();
                return;
            }
            wake = Some(wake.map_or(deadline, |t| t.min(deadline)));
        }
        if let Some(job) = &self.bootstrap {
            match job.poll() {
                Ok(None) => wake = Some(now + Duration::from_millis(10)),
                done => {
                    self.bootstrap = None;
                    match done {
                        Ok(Some(report)) if report.result.is_ok() => {
                            eprintln!("loader_us={}", report.elapsed.as_micros());
                            self.prepared = report.result.ok();
                        }
                        _ => eprintln!("graphics preload unavailable, retrying on window thread"),
                    }
                    self.request();
                }
            }
        }
        if self.editor.host.busy() {
            match self.editor.tick() {
                Err(e) => {
                    self.after_save = None;
                    self.ui.notify(
                        self.shell.language.text(Msg::SaveFailed),
                        Severity::SaveFailure,
                    );
                    self.request();
                    if self.run.active() {
                        eprintln!("storage failure {e}")
                    }
                    self.status(self.shell.language.text(Msg::Disk));
                    if self.run.active() {
                        self.failed = true;
                        el.exit()
                    }
                }
                Ok(()) if !self.editor.host.busy() => {
                    self.shell.saved();
                    self.status("");
                    self.request();
                    if !self.run.active() {
                        if self.editor.dirty() {
                            self.ui
                                .notify(self.shell.language.text(Msg::Earlier), Severity::Warning)
                        } else {
                            self.ui
                                .notify(self.shell.language.text(Msg::Success), Severity::Success)
                        }
                        if let Some((action, source)) = self.after_save.take() {
                            if !self.editor.dirty() && self.activate(action, source).is_err() {
                                self.ui.notify(
                                    self.shell.language.text(Msg::Unavailable),
                                    Severity::Error,
                                )
                            }
                        }
                    }
                }
                _ => wake = Some(now + Duration::from_millis(10)),
            }
        }
        if let Some(t) = self.schedule.retry {
            if now >= t {
                self.schedule.retry = None;
                self.request()
            } else {
                wake = Some(wake.map_or(t, |d| t.min(d)))
            }
        }
        let waiting =
            self.window.is_some() && self.bootstrap.is_none() && !self.run.has_presented();
        if let Some(t) = self.schedule.first_frame_wake(now, waiting) {
            wake = Some(wake.map_or(t, |d| d.min(t)));
        }
        if waiting {
            self.request()
        }
        if self.focus
            && self.ui.focus.is_none()
            && !self.ui.welcome
            && !self.ui.gallery
            && !self.steady
            && !self.run.active()
            && self.schedule.ready()
            && self.run.has_presented()
        {
            if now >= self.next {
                self.next = now + BLINK;
                self.blink = !self.blink;
                self.request()
            }
            wake = Some(wake.map_or(self.next, |d| self.next.min(d)));
        }
        el.set_control_flow(wake.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{editor::LOCAL, layout::Font};
    use axiom_core::command::Registry;
    use axiom_workspace::{
        Workspace,
        runtime::{Limits, Runtime},
    };

    #[test]
    fn lost_first_redraw_has_bounded_retries_and_no_idle_timer() {
        let mut s = Schedule {
            pending: true,
            ..Default::default()
        };
        let mut now = Instant::now();
        let mut deadline = s.first_frame_wake(now, true);
        for delay in [250, 500, 1000] {
            now += Duration::from_millis(delay);
            assert_eq!(deadline, Some(now));
            assert_eq!(
                s.first_frame_wake(now - Duration::from_millis(1), true),
                deadline
            );
            assert!(s.pending);
            deadline = s.first_frame_wake(now, true);
            assert!(!s.pending);
            s.pending = true;
        }
        assert_eq!(deadline, None);
        assert_eq!(s.first_frame_wake(now + Duration::from_secs(3), true), None);
        assert!(s.pending);
        s.restart();
        assert!(s.first_frame_wake(now, true).is_some());
        s.occluded = true;
        assert_eq!(s.first_frame_wake(now, true), None);
        s.occluded = false;
        assert!(s.first_frame_wake(now, true).is_some());
        assert_eq!(s.first_frame_wake(now, false), None);
        assert_eq!(s.startup_wake, None);
    }
    #[test]
    fn retry_does_not_unhide_an_unavailable_surface() {
        let mut s = Schedule {
            occluded: true,
            suspended: true,
            invalid_size: true,
            ..Default::default()
        };
        s.fail(Instant::now(), Fault::Device);
        s.restart();
        assert!(!s.ready());
        s.occluded = false;
        assert!(!s.ready());
        s.invalid_size = false;
        assert!(!s.ready());
        s.suspended = false;
        assert!(s.ready());
    }

    #[test]
    fn recovery_budget_and_resource_lifetime() {
        for (fault, discard) in [
            (Fault::Surface, true),
            (Fault::Device, true),
            (Fault::Adapter, true),
            (Fault::Resize, false),
            (Fault::Timeout, false),
            (Fault::Budget, false),
            (Fault::Shader, true),
            (Fault::Layout, false),
        ] {
            let mut schedule = Schedule::default();
            assert!(schedule.ready());
            let now = Instant::now();
            assert_eq!(schedule.fail(now, fault), discard);
            assert!(!schedule.ready());
            for _ in 1..4 {
                schedule.fail(now, fault);
            }
            assert!(schedule.paused && schedule.retry.is_none());
        }
    }
    #[test]
    fn transient_composition_and_failed_draw_preserve_history() -> Result<()> {
        let reg = Registry::with_workspace()?;
        let mut ws = Workspace::new(&reg, 11);
        let id = ws.new_document(LOCAL, 0)?;
        let mut rt = Runtime::new(Limits::compact())?;
        let host = rt.host(&mut ws, None)?;
        let editor = Editor {
            host,
            id,
            start: Instant::now(),
        };
        let layout = Layout::new().map_err(|_| "fonts")?;
        let view = Viewport::new(960, 640, 1., Font::default()).map_err(|_| "viewport")?;
        let mut app = App::new(
            editor,
            layout,
            view,
            Default::default(),
            false,
            Run::default(),
        );
        app.ime(Ime::Preedit("候".into(), Some((0, 0))))?;
        app.key(
            Key::Character("x".into()),
            Some("x"),
            ModifiersState::empty(),
        )?;
        app.ime(Ime::Disabled)?;
        assert!(app.editor.state()?.0.is_empty());
        app.ime(Ime::Commit("候補".into()))?;
        assert_eq!(app.editor.state()?.0.len_bytes(), 6);
        assert_eq!(app.present(), Err(Fault::Surface));
        assert!(app.editor.dirty());
        app.editor.key("editor.history.undo")?;
        assert!(app.editor.state()?.0.is_empty());
        app.editor.key("editor.history.redo")?;
        assert_eq!(app.editor.state()?.0.chunks().collect::<String>(), "候補");
        drop(app);
        assert!(rt.shutdown(Duration::from_secs(3))?);
        Ok(())
    }
}
