//! Standalone allocation counters for synthetic history only. See HISTORY.md.
#![forbid(unsafe_code)]
use axiom_core::{
    Byte, TextBuffer,
    command::{Access, Arg, Budget, Call, Registry, Source},
    cursor::SelectionSet,
    history::{
        store::{Policy, checkpoint},
        *,
    },
};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use std::{alloc::System, hint::black_box};
#[global_allocator]
static ALLOC: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

fn measure<T>(label: &str, f: impl FnOnce() -> T) -> T {
    let region = Region::new(ALLOC);
    let output = black_box(f());
    let stats = region.change();
    println!("{label}\t{stats:?}");
    output
}
const VIEW: ViewId = ViewId(1);
fn input(t: &Timeline<'_>) -> Result<Input> {
    Ok(Input {
        view: VIEW,
        base: t.view(VIEW)?.stamp(),
        source: Source::Keyboard,
        millis: 0,
    })
}
fn main() -> Result<()> {
    let registry = Registry::with_history()?;
    let key = Key {
        workspace: 1,
        document: 1,
        history: 1,
    };
    let buf = TextBuffer::from_text(&"a".repeat(1 << 20))?;
    let budget = Budget::default();
    let call = Call {
        arg: Arg::Text("x"),
        ..Call::new("editor.text.insert")
    };
    println!(
        "inline timeline={} outcome={}",
        size_of::<Timeline>(),
        size_of::<Outcome>()
    );
    let mut t = measure("empty", || {
        Timeline::new(&registry, key, buf, Limits::default())
    })?;
    t.attach(
        VIEW,
        SelectionSet::new(t.snapshot(), Byte(0))?,
        Access {
            read: true,
            write: true,
            interact: true,
            ..Default::default()
        },
    )?;
    measure("entry", || t.execute(input(&t)?, call, &budget))?;
    println!("retained {}", t.bytes());
    measure("typing_255", || -> Result<()> {
        for _ in 0..255 {
            t.execute(input(&t)?, call, &budget)?;
        }
        Ok(())
    })?;
    println!("group {}", t.bytes());
    measure("undo_group", || t.undo(input(&t)?, &budget))?;
    measure("branch", || t.execute(input(&t)?, call, &budget))?;
    t.execute(
        input(&t)?,
        Call::new("editor.selection.select_all"),
        &budget,
    )?;
    measure("delete", || {
        t.execute(input(&t)?, Call::new("editor.text.delete"), &budget)
    })?;
    println!("deleted {}", t.bytes());
    measure("checkpoint", || {
        checkpoint(
            &t,
            Policy {
                enabled: true,
                workspace: true,
                document: true,
                protected: true,
                bytes: 16 << 20,
            },
        )
    })?;
    measure("clear", || t.clear());
    Ok(())
}
