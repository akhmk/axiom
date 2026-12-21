//! Disposable single-threaded projection probe. Copy layout.rs, scene.rs and tokens.rs alongside it.
#![forbid(unsafe_code)]
#![allow(dead_code)]
mod layout;
mod scene;
mod tokens;

use axiom_core::{Byte, TextBuffer, cursor::SelectionSet};
use layout::{Font, Layout, Viewport};
use scene::{Canvas, Caret, Paint};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use std::{alloc::System, hint::black_box};

#[global_allocator]
static ALLOC: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

fn measure<T>(label: &str, f: impl FnOnce() -> T) -> T {
    let region = Region::new(ALLOC);
    let value = black_box(f());
    let stats = region.change();
    println!("{label}\t{stats:?}");
    value
}

struct Sink;
impl Canvas for Sink {
    fn glyph(&mut self, g: cosmic_text::PhysicalGlyph) {
        black_box(g);
    }
    fn rect(&mut self, rect: [f32; 4], color: scene::Color) {
        black_box((rect, color));
    }
}

fn main() -> Result<(), axiom_core::Error> {
    let mut l = Layout::new().unwrap();
    for repeats in [256, 32768] {
        let b =
            TextBuffer::from_text(&"fn main() {}\r\n\tlet a = 0;\n// Қазақ é\n".repeat(repeats))?;
        let s = b.view();
        println!("bytes\t{}", s.len_bytes());
        let set = SelectionSet::new(s, Byte(0))?;
        let mut v = Viewport::new(960, 640, 1.5, Font::default()).unwrap();
        let initial = measure("initial", || l.prepare(s, &set, &mut v, true).unwrap());
        let paint = Paint {
            set: &set,
            focus: true,
            blink: true,
            caret: Caret::Bar,
            decorations: &[],
            preedit: None,
        };
        measure("overlay", || initial.paint(&paint, &mut Sink).unwrap());
        v.scroll(0., v.height_px() as f64, s.line_count());
        let next = measure("scroll", || l.prepare(s, &set, &mut v, false).unwrap());
        assert_eq!(next.misses, 0);
        black_box((initial, next));
    }
    Ok(())
}
