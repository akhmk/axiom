//! Native AXIOM window and file host.
mod accessibility;
mod actions;
mod editor;
mod gpu;
mod layout;
mod probe;
mod scene;
#[path = "../../../benchmarks/src/stats.rs"]
mod stats;
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;
mod tokens;
mod ui;
#[cfg(test)]
mod ui_tests;
mod window;

use axiom_core::command::Registry;
use axiom_workspace::{
    Rules, Vault, Workspace,
    runtime::{Limits, Priority, Request, Runtime},
};
use editor::{Editor, LOCAL};
use gpu::Options;
use layout::{Font, Layout, Viewport};
use probe::{Fixture, Mode, Run};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
use winit::event_loop::EventLoop;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn main() -> Result<()> {
    let start = Instant::now();
    let mut options = Options::default();
    let mut mode = Mode::Interactive;
    let mut path = None;
    let mut gallery = false;
    let mut high_contrast = false;
    let mut language = ui::locale::Language::default();
    let mut rtl = false;
    let mut clipboard_probe = false;
    let mut steady = false;
    let mut font = Font::default();
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--capture-probe") => {
                mode = Mode::Smoke;
                options.capture = true;
            }
            Some("--clipboard-probe") => {
                mode = Mode::Smoke;
                clipboard_probe = true;
            }
            Some("--probe") => mode = Mode::Smoke,
            Some("--bench") => mode = Mode::Scroll,
            Some("--busy") => mode = Mode::Busy,
            Some("--many") => mode = Mode::Many,
            Some("--gallery") => gallery = true,
            Some("--high-contrast") => high_contrast = true,
            Some("--rtl") => rtl = true,
            Some("--lang") => {
                language = args
                    .next()
                    .as_deref()
                    .and_then(|code| code.to_str())
                    .and_then(ui::locale::Language::parse)
                    .ok_or("--lang expects en, ru or kk")?
            }
            Some("--steady") => steady = true,
            Some("--font") => {
                font.family = args
                    .next()
                    .and_then(|a| a.into_string().ok())
                    .ok_or("font name required")?
            }
            Some("--ligatures") => font.ligatures = true,
            Some("--high") => options.power = wgpu::PowerPreference::HighPerformance,
            Some("--software") => options.software = true,
            Some("--dx12") => options.backends = wgpu::Backends::DX12,
            Some("--vulkan") => options.backends = wgpu::Backends::VULKAN,
            Some("--metal") => options.backends = wgpu::Backends::METAL,
            Some(s) if s.starts_with("--") => return Err("unknown option".into()),
            _ if path.is_none() => path = Some(PathBuf::from(arg)),
            _ => return Err("expected a single local file".into()),
        }
    }
    if (options.capture || clipboard_probe) && mode != Mode::Smoke {
        return Err("synthetic probe only".into());
    }
    let fixture = if matches!(mode, Mode::Smoke | Mode::Busy | Mode::Many) {
        if path.is_some() {
            return Err("synthetic probes cannot take a file".into());
        }
        let f = Fixture::create()?;
        path = Some(f.file());
        Some(f)
    } else {
        None
    };
    if gallery && (path.is_some() || mode != Mode::Interactive) {
        return Err("gallery takes no file".into());
    }
    let empty = path.is_none();
    if empty && mode != Mode::Interactive {
        return Err("file required".into());
    }
    let path = path.map(std::path::absolute).transpose()?;
    let registry = Registry::with_workspace()?;
    let mut workspace = Workspace::new(&registry, 11);
    let mut rt = Runtime::new(Limits::default())?;
    let vault = if mode == Mode::Busy {
        let dir = &fixture.as_ref().ok_or("missing disposable root")?.0;
        workspace.add_root(LOCAL, &dir.join("tree"), Rules::default())?;
        Some(Vault::open(dir, 11, [11; 32], probe::POLICY)?)
    } else {
        None
    };
    let mut host = rt.host(&mut workspace, vault)?;
    let load = path.map(|p| host.load(LOCAL, p, None, None)).transpose()?;
    // Only the Windows loader runs here. The window owner still chooses a
    // compatible adapter, creates the surface and owns every device generation.
    let mut graphics = None;
    let bootstrap = if options.preload_vulkan() {
        // Process-owned, no document access. File loading reserves the full
        // workspace share. Charge driver discovery to the remaining host budget.
        let scope = rt.open(u128::from_le_bytes(*b"axiom-gpu-loader"))?;
        graphics = Some(scope);
        let mut request = Request::new(scope, Priority::User);
        request.bytes = 96 << 20;
        Some(rt.read(request, |ctx| {
            ctx.check()?;
            Ok(gpu::instance(wgpu::Backends::VULKAN))
        })?)
    } else {
        None
    };
    let discovery = Instant::now();
    let layout = Layout::new().map_err(|_| "no usable fonts")?;
    eprintln!("font_discovery_us={}", discovery.elapsed().as_micros());
    let id = if let Some(load) = load {
        host.install(
            LOCAL,
            load.wait(Duration::from_secs(30))?
                .ok_or("file load timeout")?
                .result?,
        )?
    } else {
        host.exclusive()?.new_document(LOCAL, 0)?
    };
    let mut editor = Editor { host, id, start };
    if mode == Mode::Many {
        for line in 1..512 {
            let byte = editor.state()?.0.line_start(axiom_core::Line(line))?;
            editor.point(byte, true)?;
        }
        editor.key("editor.selection.right")?;
        if editor.state()?.1.cursors().len() != 512 {
            return Err("selection workload".into());
        }
    }
    let mut run = Run::default();
    run.mode = mode;
    run.clipboard = clipboard_probe;
    run.fixture = fixture.as_ref().map(Fixture::file);
    if mode == Mode::Busy {
        run.load(&rt, &editor)?
    }
    let view = Viewport::new(960, 640, 1., font).map_err(|_| "font configuration")?;
    let mut app = window::App::new(editor, layout, view, options, steady, run);
    app.bootstrap = bootstrap;
    app.ui.welcome = empty && !gallery;
    app.ui.gallery = gallery;
    app.shell.high_contrast = high_contrast;
    app.shell.language = language;
    app.shell.rtl = rtl;
    if gallery {
        app.field = Some(actions::Field::new(&registry)?);
        app.ui.outline.expanded = true
    }
    let events = EventLoop::<accesskit_winit::Event>::with_user_event().build()?;
    app.proxy = Some(events.create_proxy());
    events.run_app(&mut app)?;
    let failed = app.failed || (app.run.active() && !app.run.done);
    for task in &app.run.work {
        task.cancel();
    }
    while app.editor.host.busy() {
        app.editor.tick()?;
        std::thread::sleep(Duration::from_millis(5))
    }
    drop(app);
    if let Some(scope) = graphics {
        rt.close(scope)?;
    }
    if !rt.shutdown(Duration::from_secs(10))? {
        return Err("runtime did not shut down".into());
    }
    if failed {
        return Err("presentation stopped".into());
    }
    if mode == Mode::Smoke {
        let bytes = std::fs::read(fixture.as_ref().ok_or("missing fixture")?.file())?;
        if bytes != format!("X{}", probe::SOURCE.repeat(256)).as_bytes() {
            return Err("round trip mismatch".into());
        }
    }
    if mode != Mode::Interactive {
        println!("status\tpassed")
    }
    Ok(())
}
