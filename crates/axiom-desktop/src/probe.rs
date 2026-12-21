//! Explicit bounded workloads. Only a newly created synthetic fixture may be saved.
use crate::ui::locale::Msg;
use crate::{Result, editor::LOCAL, gpu::Metrics, stats, window::App};
use axiom_workspace::{
    Privacy,
    runtime::{Handle, Priority, Request, Runtime, Trigger},
};
use std::{
    fs,
    hint::black_box,
    path::PathBuf,
    time::{Duration, Instant},
};
use winit::{
    dpi::PhysicalSize,
    event_loop::ActiveEventLoop,
    keyboard::{Key, ModifiersState, NamedKey},
};

#[derive(Default, Copy, Clone, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Interactive,
    Smoke,
    Scroll,
    Busy,
    Many,
}
pub const POLICY: Privacy = Privacy {
    enabled: true,
    private: true,
    history: true,
    bytes: 8 << 20,
};
pub const SOURCE: &str =
    "fn main() { println!(\"Әлем\"); }\r\n\tlet é = \"👩🏽‍💻\";\n// عربي abc שלום 中文 한글 日本語\n";
pub struct Fixture(pub PathBuf);
impl Fixture {
    pub fn create() -> Result<Self> {
        let path = fs::canonicalize(std::env::temp_dir())?
            .join(format!("axiom-render-{}", std::process::id()));
        let dir = &mut fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            dir.mode(0o700);
        }
        dir.create(&path)?;
        let f = Self(path);
        fs::create_dir(f.0.join("tree"))?;
        fs::write(f.file(), SOURCE.repeat(256))?;
        Ok(f)
    }
    pub fn file(&self) -> PathBuf {
        self.0.join("tree").join("test.rs")
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        if fs::remove_dir_all(&self.0).is_err() {
            eprintln!("fixture cleanup failed")
        }
    }
}
#[derive(Default)]
pub struct Run {
    pub ui_times: Vec<u64>,
    pub clipboard: bool,
    pub fixture: Option<PathBuf>,
    pub mode: Mode,
    pub done: bool,
    pub expect_loss: bool,
    step: usize,
    samples: [Vec<u64>; 7],
    frame_counts: Vec<[usize; 6]>,
    previous: Option<Instant>,
    last_input: Option<(Instant, u64)>,
    pub scan: Option<Handle<axiom_workspace::runtime::Scan>>,
    pub work: Vec<Handle<()>>,
    pub checkpoints: usize,
    pub scans: usize,
}
/// Synthetic probe only. Write BGRA samples to the caller's stream, never to a workspace path.
pub fn capture(
    i: usize,
    w: u32,
    h: u32,
    pitch: u32,
    pixels: &[u8],
    bgra: bool,
) -> std::result::Result<(), crate::gpu::Fault> {
    use std::fmt::Write;
    let mut out = String::with_capacity((w * h * 8) as usize);
    for row in pixels.chunks_exact(pitch as usize) {
        for p in row[..(w * 4) as usize].chunks_exact(4) {
            let (r, b) = if bgra { (p[2], p[0]) } else { (p[0], p[2]) };
            write!(&mut out, "{b:02x}{:02x}{r:02x}ff", p[1])
                .map_err(|_| crate::gpu::Fault::Budget)?
        }
    }
    println!("bgra\t{i}\t{w}\t{h}\t{out}");
    Ok(())
}
impl Run {
    pub fn capture_step(&self, enabled: bool) -> Option<usize> {
        (enabled && self.mode == Mode::Smoke && matches!(self.step, 0 | 12 | 15 | 18 | 19))
            .then_some(self.step)
    }
    pub fn has_presented(&self) -> bool {
        self.previous.is_some()
    }

    pub fn active(&self) -> bool {
        self.mode != Mode::Interactive
    }
    pub fn load(&mut self, rt: &Runtime, editor: &crate::editor::Editor<'_, '_>) -> Result<()> {
        let snapshot = editor.state()?.0.clone();
        let mut request = Request::new(editor.host.scope(), Priority::Background);
        request.bytes = 1 << 20;
        request.bytes += snapshot.len_bytes();
        self.work.push(rt.cpu(request, move |ctx| {
            let mut n = 0u64;
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(30) {
                ctx.check()?;
                for chunk in snapshot.clone().chunks() {
                    for b in chunk.bytes() {
                        n = n.wrapping_mul(31).wrapping_add(b as u64)
                    }
                }
                black_box(n);
            }
            Ok(())
        })?);
        Ok(())
    }
    pub fn sample(
        &mut self,
        t: Instant,
        layout: Duration,
        m: Metrics,
        lines: usize,
        misses: usize,
        origin: Instant,
    ) {
        let now = Instant::now();
        if self.previous.is_none() {
            eprintln!(
                "first_present_return_us={} rows={lines} layout_us={} prepare_us={} misses={} quads={}",
                origin.elapsed().as_micros(),
                layout.as_micros(),
                m.prepare_us,
                m.misses,
                m.instances
            )
        }
        let previous = self.previous.replace(now);
        if !self.active() || self.frame_counts.len() >= 256 {
            return;
        }
        if let (Some(last), Some((input, dispatch))) = (previous, self.last_input.take()) {
            let row = [
                t.elapsed().as_nanos() as u64,
                layout.as_nanos() as u64,
                m.prepare_us as u64 * 1000,
                m.acquire_us as u64 * 1000,
                (now - last).as_nanos() as u64,
                dispatch,
                (now - input).as_nanos() as u64,
            ];
            for (col, n) in self.samples.iter_mut().zip(row) {
                col.push(n)
            }
        }
        self.frame_counts.push([
            self.step,
            lines,
            misses,
            m.hits as usize,
            m.misses as usize,
            m.instances,
        ]);
    }
    fn finish(&mut self) -> Result<()> {
        for [step, lines, misses, hits, cold, quads] in &self.frame_counts {
            println!("frame\t{step}\t{lines}\t{misses}\t{hits}\t{cold}\t{quads}")
        }
        for (name, col) in [
            "render",
            "layout",
            "batch",
            "acquire",
            "interval",
            "input",
            "input_present",
        ]
        .iter()
        .zip(&self.samples)
        {
            let s = stats::summarize(col)?;
            println!(
                "ns\t{name}\t{}\t{}\t{:?}\t{:?}\t{col:?}",
                s.n, s.median, s.p95, s.p99
            );
        }
        let u = stats::summarize(&self.ui_times)?;
        println!(
            "ns\tui\t{}\t{}\t{:?}\t{:?}\t{:?}",
            u.n, u.median, u.p95, u.p99, self.ui_times
        );
        let pacing = &self.samples[4];
        println!(
            "submit_fps\t{:.2}\tscans\t{}\tcheckpoints\t{}",
            1e9 * pacing.len() as f64 / pacing.iter().sum::<u64>() as f64,
            self.scans,
            self.checkpoints
        );
        self.done = true;
        Ok(())
    }
}
impl App<'_, '_> {
    pub fn advance(&mut self, el: &ActiveEventLoop) -> Result<()> {
        if self.editor.start.elapsed() > Duration::from_secs(60) {
            return Err("probe timeout".into());
        }
        use crate::ui::{Act, Overlay};
        use axiom_core::command::Source;
        let i = self.run.step;
        let t = Instant::now();
        let mods = ModifiersState::empty();
        let ctrl = if cfg!(target_os = "macos") {
            ModifiersState::SUPER
        } else {
            ModifiersState::CONTROL
        };
        match self.run.mode {
            Mode::Interactive => return Ok(()),
            Mode::Smoke => match i {
                0 => {
                    self.motion(
                        self.shell.editor.0 + self.view.margin(),
                        self.shell.editor.1 + 2.,
                    )?;
                    self.pointer_event(false, true, true)?;
                    self.pointer_event(false, true, false)?;
                }
                1 => self.key(Key::Character("X".into()), Some("X"), mods)?,
                2 => self.key(Key::Character("z".into()), None, ctrl)?,
                3 => {
                    if self.editor.state()?.0.len_bytes() != SOURCE.len() * 256 {
                        return Err("undo".into());
                    }
                    self.key(Key::Character("y".into()), None, ctrl)?
                }
                4 => self.key(
                    Key::Named(NamedKey::ArrowRight),
                    None,
                    ModifiersState::SHIFT,
                )?,
                5 => self.click(self.view.margin(), self.view.height_px() + 2., true)?,
                6 => {
                    if self.editor.state()?.1.cursors().len() != 2 {
                        return Err("multiple cursors".into());
                    }
                    self.scroll(0., 85.)?
                }
                7 => {
                    let w = self.window.as_ref().ok_or("missing window")?;
                    if let Some(size) = w.request_inner_size(PhysicalSize::new(810, 510)) {
                        self.resize(size, w.scale_factor());
                    }
                }
                8 => {
                    let w = self.window.as_ref().ok_or("missing window")?;
                    if (self.shell.width, self.shell.height) != (810, 510)
                        || w.inner_size() != PhysicalSize::new(810, 510)
                    {
                        // Resize may complete asynchronously. Wait for the OS
                        // notification rather than submitting frames in a loop.
                        return Ok(());
                    }
                    self.gpu.as_ref().ok_or("missing device")?.simulate_loss();
                    self.run.expect_loss = true;
                }
                9 => {
                    if self.run.expect_loss
                        || !self.editor.dirty()
                        || self.editor.state()?.1.cursors().len() != 2
                    {
                        return Err("device recovery lost editor state".into());
                    }
                    self.key(Key::Character("+".into()), None, ctrl)?
                }
                10 => {
                    if self.view.font.size != 17. {
                        return Err("zoom failed".into());
                    }
                    self.activate(Act::Save, Source::Keyboard)?
                }
                _ if self.editor.host.busy() => return Ok(()),
                11 => {
                    if self.editor.dirty()
                        || !self
                            .shell
                            .status
                            .contains(self.shell.language.text(Msg::Saved))
                    {
                        return Err("unsaved".into());
                    }
                    self.route(Key::Named(NamedKey::ContextMenu), None)?
                }
                12 => {
                    if !matches!(
                        self.ui.overlay,
                        Some(Overlay::Popup(crate::ui::Menu::Context, ..))
                    ) {
                        return Err("missing context menu".into());
                    }
                    self.assist(crate::ui::node_id(Act::All), accesskit::Action::Click)?
                }
                13 => {
                    let (s, v) = self.editor.state()?;
                    if v.primary().selection.range().end.0 != s.len_bytes() {
                        return Err("select all".into());
                    }
                    if self.run.clipboard {
                        self.activate(Act::Copy, Source::Keyboard)?;
                        self.activate(Act::Cut, Source::Keyboard)?;
                        if !self.editor.state()?.0.is_empty() {
                            return Err("cut".into());
                        }
                        self.activate(Act::Paste, Source::Keyboard)?;
                        if self.editor.state()?.0.chunks().collect::<String>()
                            != format!("X{}", SOURCE.repeat(256))
                        {
                            return Err("paste".into());
                        }
                        // Isolated display only. A rejected cut must never delete a suffix
                        // that native NUL-terminated clipboard formats cannot represent.
                        self.editor.insert("before\0after")?;
                        self.activate(Act::All, Source::Keyboard)?;
                        let before = self.editor.state()?.0.version();
                        self.activate(Act::Cut, Source::Keyboard)?;
                        if self.editor.state()?.0.version() != before
                            || self.clipboard.as_mut().ok_or("clipboard")?.get_text()?
                                != format!("X{}", SOURCE.repeat(256))
                        {
                            return Err("lossy cut".into());
                        }
                        self.ui.clear_notice();
                        self.activate(Act::Undo, Source::Keyboard)?;
                    }
                    self.editor.insert("disposable")?;
                }
                14 => self.activate(Act::Close, Source::Keyboard)?,
                15 => {
                    if !matches!(self.ui.overlay, Some(Overlay::Confirm(Act::Close)))
                        || self.ui.focus != Some(Act::Cancel)
                    {
                        return Err("modal focus".into());
                    }
                    self.route(Key::Named(NamedKey::Escape), None)?
                }
                16 => {
                    if !self.editor.dirty() {
                        return Err("lost draft".into());
                    }
                    self.activate(Act::Close, Source::Keyboard)?
                }
                17 => self.activate(Act::Discard, Source::Pointer)?,
                18 => {
                    if !self.ui.welcome || self.editor.dirty() {
                        return Err("close".into());
                    }
                    self.begin_load(self.run.fixture.clone().ok_or("fixture")?, Source::Keyboard)?
                }
                19 => {
                    if self.shell.progress.as_deref() != Some(self.shell.status.as_str())
                        || self.shell.items.iter().all(|i| i.action != Act::Stop)
                    {
                        return Err("missing progress".into());
                    }
                    self.activate(Act::Stop, Source::Keyboard)?
                }
                _ if self.loading.is_some() => return Ok(()),
                20 => {
                    if !self.ui.welcome {
                        return Err("cancelled load installed".into());
                    }
                    self.begin_load(self.run.fixture.clone().ok_or("fixture")?, Source::Keyboard)?
                }
                _ => {
                    if self.ui.welcome
                        || self.editor.state()?.0.len_bytes() != SOURCE.len() * 256 + 1
                        || self.editor.dirty()
                    {
                        return Err("close".into());
                    }
                    self.run.finish()?;
                    el.exit();
                    return Ok(());
                }
            },
            Mode::Scroll | Mode::Busy | Mode::Many => {
                if i >= 120 {
                    if self.editor.host.busy() {
                        return Ok(());
                    }
                    if self.run.mode == Mode::Busy
                        && (self.run.checkpoints == 0
                            || self.run.scans == 0
                            || self.run.scan.is_some())
                    {
                        return Err("incomplete background workload".into());
                    }
                    self.run.finish()?;
                    el.exit();
                    return Ok(());
                }
                if self.run.mode == Mode::Busy {
                    if i % 30 == 0 && !self.editor.host.busy() {
                        if let Some(scan) = self.editor.host.reconcile(LOCAL, i as u64, true)? {
                            self.run.scans += 1;
                            self.run.scan = Some(scan);
                        }
                        if self
                            .editor
                            .host
                            .checkpoint(POLICY, i as u64, i as u64 + 1, Trigger::Explicit)?
                            .is_some()
                        {
                            self.run.checkpoints += 1
                        }
                    }
                    if let Some(scan) = &self.run.scan {
                        if let Some(report) = scan.poll()? {
                            report.result?;
                            self.run.scan = None
                        }
                    }
                }
                if self.run.mode != Mode::Many && i % 20 == 0 {
                    self.editor.insert("x")?
                }
                if self.run.mode != Mode::Many && i % 20 == 1 {
                    self.editor.key("editor.history.undo")?
                }
                self.scroll(
                    0.,
                    if i % 60 < 30 {
                        self.view.height_px() as f64
                    } else {
                        -(self.view.height_px() as f64)
                    },
                )?;
            }
        }
        self.run.step += 1;
        self.run.last_input = Some((t, t.elapsed().as_nanos() as u64));
        self.request();
        Ok(())
    }
}
