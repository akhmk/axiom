//! Standalone single-threaded probe. Keep outside timing builds.
#![forbid(unsafe_code)]
use axiom_core::{Byte, TextBuffer, command::*, cursor::SelectionSet};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use std::{alloc::System, hint::black_box};

#[global_allocator]
static ALLOC: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

fn measure<T>(label: &str, action: impl FnOnce() -> T) -> T {
    let r = Region::new(ALLOC);
    let value = black_box(action());
    let result = r.change();
    println!("{label}\t{result:?}");
    value
}

fn main() -> Result<(), Failure> {
    println!(
        "inline session={} request={} plan={} receipt={}",
        size_of::<Session>(),
        size_of::<Request>(),
        size_of::<Plan>(),
        size_of::<Receipt>()
    );
    let r = measure("registry", Registry::new)?;
    let mut b = TextBuffer::from_text("ab")?;
    let mut s = Session::new(
        &r,
        SelectionSet::new(b.view(), Byte(0))?,
        Access {
            read: true,
            write: true,
            interact: true,
            ..Default::default()
        },
    )?;
    let budget = Budget::default();
    let source = Source::Keyboard;
    let call = Call::new("editor.cursor.right");
    let p = measure("prepare", || {
        s.prepare(
            b.view(),
            source,
            Request {
                base: s.stamp(),
                call,
            },
        )
    })?;
    measure("move", || s.apply(&mut b, p, &budget))?;
    let insert = Call {
        arg: Arg::Text("x"),
        ..Call::new("editor.text.insert")
    };
    measure("insert", || s.dispatch(&mut b, source, insert, &budget))?;
    Ok(())
}
