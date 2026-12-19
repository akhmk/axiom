//! Command component measurements using the Phase 04 sample protocol.
use crate::{buffer::Case, platform};
use axiom_core::{
    Byte, TextBuffer,
    command::{keys::*, *},
    cursor::{Selection, SelectionSet},
};
use std::{
    hint::black_box,
    io::{Error, Result},
    time::{Duration, Instant},
};

fn check(ok: bool) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Error::other("unexpected command result"))
    }
}
pub(crate) fn run(mode: &str) -> Result<()> {
    println!(
        "AXIOM-COMMAND\t1\t{mode}\t{}\t{}\t{}\t{}\t{}",
        env!("BUILD_TARGET"),
        env!("BUILD_RUSTC"),
        env!("PROFILE_NAME"),
        env!("BUILD_REV"),
        env!("TREE")
    );
    println!("environment\t{:?}", platform::metadata());
    let end = Instant::now() + Duration::from_secs(120);
    let n = if mode == "smoke" { 10 } else { 1000 };
    let right = Call::new("editor.cursor.right");
    let left = Call::new("editor.cursor.left");
    let select = Call::new("editor.selection.right");
    let insert = Call {
        arg: Arg::Text("x"),
        ..Call::new("editor.text.insert")
    };
    let src = Source::Keyboard;
    let access = Access {
        read: true,
        write: true,
        interact: true,
        ..Default::default()
    };
    let budget = Budget::default();
    for size in match mode {
        "smoke" => &[100][..],
        "stress" => &[10000][..],
        _ => &[100, 1000][..],
    } {
        let mut r = Registry::new().map_err(Error::other)?;
        let real = r.commands().count();
        for i in real..*size {
            r.reserve("bench.fixture", &format!("ext.bench.fixture.c{i}"), 1)
                .map_err(Error::other)?;
        }
        let case = Case {
            kind: "registry",
            size: *size,
            end,
        };
        let name = format!("ext.bench.fixture.c{}", *size - 1);
        for (label, id, real) in [("lookup100", right.id, true), ("reserved100", &name, false)] {
            case.measure(label, n, 100, |_| {
                let start = Instant::now();
                let mut correct = 0;
                for _ in 0..100 {
                    let result = black_box(&r).lookup(black_box(id));
                    correct += usize::from(if real {
                        result.is_ok()
                    } else {
                        matches!(result, Err(Failure::Unsupported))
                    });
                }
                let elapsed = start.elapsed();
                check(correct == 100)?;
                Ok((elapsed, ()))
            })?;
        }
    }
    let r = Registry::new().map_err(Error::other)?;
    let b = TextBuffer::from_text("ab").map_err(Error::other)?;
    let s = Session::new(
        &r,
        SelectionSet::new(b.view(), Byte(0)).map_err(Error::other)?,
        access,
    )
    .map_err(Error::other)?;
    let d = r.lookup(insert.id).map_err(Error::other)?;
    let case = Case {
        kind: "builtin",
        size: r.commands().count(),
        end,
    };
    let request = Request {
        base: s.stamp(),
        call: insert,
    };
    let mut bindings = Bindings::default();
    let scope = Scope {
        focus: None,
        mode: None,
        layer: Layer::User,
    };
    let key = Stroke(Key::Physical(4), 2);
    bindings
        .bind(&r, &[key], scope, right)
        .map_err(Error::other)?;
    let mut resolver = bindings.resolver(200).map_err(Error::other)?;
    let ctx = Context {
        focus: 1,
        mode: s.mode(),
        stamp: s.stamp(),
    };
    for name in ["validate100", "prepare100", "deny100", "key100"] {
        case.measure(name, n, 100, |_| {
            let mut ok = true;
            let start = Instant::now();
            for _ in 0..100 {
                ok &= match name {
                    "validate100" => black_box(d).validate(1, black_box(insert.arg), 1).is_ok(),
                    "prepare100" => black_box(s.prepare(b.view(), src, black_box(request))).is_ok(),
                    "deny100" => matches!(
                        s.prepare(b.view(), Source::Agent, black_box(request)),
                        Err(Failure::Denied)
                    ),
                    _ => matches!(
                        resolver.press(ctx, black_box(key), 0, false),
                        Ok(Resolution::Match(_))
                    ),
                };
            }
            let elapsed = start.elapsed();
            check(ok)?;
            Ok((elapsed, ()))
        })?;
    }
    let steps = [right, left];
    let m = Macro::import(&r, &steps).map_err(Error::other)?;
    for (label, c) in [
        ("noop", left),
        ("move", right),
        ("select", select),
        ("insert", insert),
        ("sequence", right),
        ("macro", right),
    ] {
        case.measure(label, n, 1, |_| {
            let mut b = TextBuffer::from_text("ab").map_err(Error::other)?;
            let mut v = Session::new(
                &r,
                SelectionSet::new(b.view(), Byte(0)).map_err(Error::other)?,
                access,
            )
            .map_err(Error::other)?;
            let start = Instant::now();
            let result = match label {
                "sequence" => {
                    v.sequence(&mut b, src, &steps, false, &budget, drop)
                        .completed
                        == 2
                }
                "macro" => v.play(&mut b, src, &m, &budget, drop).completed == 2,
                _ => v.dispatch(&mut b, src, black_box(c), &budget).is_ok(),
            };
            let elapsed = start.elapsed();
            let range = v.view().primary().selection.range();
            let expected = match label {
                "move" | "insert" => Byte(1)..Byte(1),
                "select" => Byte(0)..Byte(1),
                _ => Byte(0)..Byte(0),
            };
            check(
                result
                    && range == expected
                    && b.view().len_bytes() == if label == "insert" { 3 } else { 2 },
            )?;
            Ok((elapsed, ()))
        })?;
    }
    let count = if mode == "smoke" { 10 } else { 1000 };
    let input: Vec<_> = (0..count).map(|i| Selection::caret(Byte(i))).collect();
    let text = "a".repeat(count);
    Case {
        kind: "carets",
        size: count,
        end,
    }
    .measure("insert_many", n.min(100), count, |_| {
        let mut b = TextBuffer::from_text(&text).map_err(Error::other)?;
        let view =
            SelectionSet::from_selections(b.view(), &input, 0, count).map_err(Error::other)?;
        let mut v = Session::new(&r, view, access).map_err(Error::other)?;
        let start = Instant::now();
        let event = v
            .dispatch(&mut b, src, insert, &budget)
            .map_err(Error::other)?;
        let elapsed = start.elapsed();
        check(
            event.changed
                && b.view().chunks().flat_map(str::bytes).eq(b"xa"
                    .iter()
                    .copied()
                    .cycle()
                    .take(2 * count)),
        )?;
        Ok((elapsed, event))
    })?;
    println!("status\tpassed");
    Ok(())
}
