//! Standalone shell projection. See docs/engineering/NATIVE_UI.md.
#![forbid(unsafe_code)]
#![allow(dead_code)]
mod editor;
mod layout;
mod scene;
mod tokens;
mod ui;

use axiom_core::command::Registry;
use axiom_workspace::{
    Workspace,
    runtime::{Limits, Runtime},
};
use editor::{Editor, LOCAL};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use std::{
    alloc::System,
    hint::black_box,
    time::{Duration, Instant},
};
use ui::{Menu, Overlay, Shell, State};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
#[global_allocator]
static ALLOC: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

fn main() -> Result<()> {
    let registry = Registry::with_workspace()?;
    let mut w = Workspace::new(&registry, 12);
    let id = w.new_document(LOCAL, 0)?;
    let mut rt = Runtime::new(Limits::compact())?;
    let host = rt.host(&mut w, None)?;
    let mut editor = Editor {
        host,
        id,
        start: Instant::now(),
    };
    editor.insert(&"fn main() {}\n".repeat(500))?;
    let (s, v) = editor.state()?;
    let mut layout = layout::Layout::new().map_err(|_| "fonts")?;
    let mut view = layout::Viewport::new(864, 529, 1.5, Default::default()).map_err(|_| "size")?;
    let frame = layout
        .prepare(s, v, &mut view, false)
        .map_err(|_| "frame")?;
    let mut shell = Shell::default();
    shell.resize(960, 640, 1.5);
    let mut state = State::default();
    for (label, n) in [("initial", 1), ("warm", 100), ("menu", 100), ("tree", 100)] {
        if label == "menu" {
            state.open(Overlay::Popup(Menu::File, 96., 57.));
        }
        if label == "tree" {
            state.dismiss();
            state.gallery = true;
            state.outline.expanded = true;
        }
        let sample = Region::new(ALLOC);
        for i in 0..n {
            state.outline.select(i * 97, 100000);
            shell.build(&mut layout, &state, &editor, &frame, false)?;
            black_box(&shell.draws);
        }
        let delta = sample.change();
        println!("{label}\t{n}\t{delta:?}");
    }
    drop(editor);
    assert!(rt.shutdown(Duration::from_secs(5))?);
    Ok(())
}
