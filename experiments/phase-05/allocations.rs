//! Single-threaded diagnostic. See TEXT_BUFFER.md for isolated build instructions.
#![forbid(unsafe_code)]
use axiom_core::{Byte, Edit, Error, TextBuffer};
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

fn main() -> Result<(), Error> {
    for size in [0, 1024, 1 << 20, 100 << 20] {
        let text = "x".repeat(size);
        println!("bytes\t{size}");
        let mut b = measure("construct", || TextBuffer::from_text(&text))?;
        let old = measure("snapshot", || b.snapshot());
        let copy = measure("clone", || old.clone());
        let at = Byte(size / 2);
        let delta = measure("insert", || b.insert(old.version(), at, "λ"))?;
        assert_eq!(copy.len_bytes(), size);
        assert_eq!(b.view().len_bytes(), size + 2);
        measure("drop_delta", || drop(delta));
        measure("release_old", || drop((old, copy)));
        measure("delete_all", || {
            b.delete(b.version(), Byte(0)..b.view().end())
        })?;
        assert!(b.view().is_empty());
    }
    let text = "x".repeat(1 << 20);
    for count in [1, 32, 4096] {
        let mut b = TextBuffer::from_text(&text)?;
        let edits: Vec<_> = (0..count)
            .map(|i| {
                let at = Byte(i * text.len() / count);
                Edit {
                    range: at..at,
                    text: "!",
                }
            })
            .collect();
        println!("edits\t{count}");
        let old = b.snapshot();
        let changes = measure("batch", || b.apply_edits(old.version(), &edits))?;
        assert_eq!(changes.changes().len(), count);
        assert_eq!(b.view().len_bytes(), text.len() + count);
        measure("drop_delta", || drop(changes));
        measure("release_old", || drop(old));
    }
    let mut b = TextBuffer::from_text(&text)?;
    let old = b.snapshot();
    let end = old.end();
    let edits = [
        Edit {
            range: Byte(0)..end,
            text: &text,
        },
        Edit {
            range: end..end,
            text: "!",
        },
    ];
    let changes = measure("mixed", || b.apply_edits(old.version(), &edits))?;
    assert_eq!(changes.changes().len(), 1);
    assert!(old.chunks().flat_map(str::bytes).eq(text.bytes()));
    assert!(
        b.view()
            .chunks()
            .flat_map(str::bytes)
            .eq(text.bytes().chain([b'!']))
    );
    Ok(())
}
