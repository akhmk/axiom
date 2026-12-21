//! Isolated, single-threaded allocation counts. See CURSOR_ENGINE.md.
#![forbid(unsafe_code)]
use axiom_core::{Byte, Error, TextBuffer, cursor::*};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use std::{alloc::System, hint::black_box};

#[global_allocator]
static ALLOC: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

fn measure<T>(name: &str, f: impl FnOnce() -> T) -> T {
    let region = Region::new(ALLOC);
    let value = black_box(f());
    let stats = region.change();
    println!("{name}\t{stats:?}");
    value
}

fn main() -> Result<(), Error> {
    println!(
        "inline cursor={} selection={} view={} plan={}",
        size_of::<Cursor>(),
        size_of::<Selection>(),
        size_of::<SelectionSet>(),
        size_of::<EditingPlan>()
    );
    for count in [1, 10, 100, 1000, 10000] {
        println!("count\t{count}");
        let mut b = TextBuffer::from_text(&"getUserName \n".repeat(count))?;
        let input: Vec<_> = (0..count).map(|i| Selection::caret(Byte(i * 13))).collect();
        let mut view = measure("admit", || {
            SelectionSet::from_selections(b.view(), &input, 0, count)
        })?;
        let mut reader = view.clone();
        let mut other = view.clone();
        measure("move", || {
            other.move_by(b.view(), Motion::Grapheme(Direction::Forward), 1, false)
        })?;
        measure("find", || {
            other.occurrences(b.view(), "User", Find::default(), Occurrence::All)
        })?;
        assert_eq!(other.cursors().len(), count);
        let old = b.snapshot();
        let plan = measure("plan", || view.plan(&old, Action::Replace("!")))?;
        let delta = measure("apply", || plan.apply(&mut b, &mut view))?;
        measure("remap", || reader.remap(&old, b.view(), &delta))?;
        assert_eq!(reader, view);
    }
    let b = TextBuffer::from_text(&"a".repeat(100 << 20))?;
    let mut view = SelectionSet::new(b.view(), Byte(0))?;
    measure("select_100_mib", || view.select_all(b.view()))?;
    assert_eq!(view.primary().selection.range(), Byte(0)..b.view().end());
    Ok(())
}
