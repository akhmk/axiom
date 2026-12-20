//! Explicit bounded workloads. Only a newly created synthetic fixture may be saved.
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
impl Run {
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
                0 => self.click(self.view.margin(), 2., false)?,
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
                    if (self.view.width, self.view.height) != (810, 510)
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
                    self.key(Key::Character("s".into()), None, ctrl)?
                }
                _ if self.editor.host.busy() => return Ok(()),
                _ => {
                    if self.editor.dirty() {
                        return Err("unsaved".into());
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
