//! Synthetic, bounded history measurements. No user file inputs.
use crate::{buffer::Case, platform};
use axiom_core::{
    Byte, TextBuffer,
    command::{Access, Arg, Budget, Call, Registry, Source},
    cursor::{Selection, SelectionSet},
    history::{
        Input, Key, Limits, Timeline, ViewId,
        store::{self, Policy, Store},
    },
};
use std::{
    fs::{File, OpenOptions},
    io::{Error, Result},
    time::{Duration, Instant},
};
const VIEW: ViewId = ViewId(1);
const KEY: Key = Key {
    workspace: 1,
    document: 1,
    history: 1,
};
// Synthetic test data only. No production grants or user-chosen paths.
const POLICY: Policy = Policy {
    enabled: true,
    protected: true,
    workspace: true,
    document: true,
    bytes: 512 << 20,
};
fn check(v: bool) -> Result<()> {
    if v {
        Ok(())
    } else {
        Err(Error::other("history fixture mismatch"))
    }
}
fn setup<'a>(r: &'a Registry, text: &str, k: usize) -> Result<Timeline<'a>> {
    let b = TextBuffer::from_text(text).map_err(Error::other)?;
    let input: Vec<_> = (0..k).map(|i| Selection::caret(Byte(i))).collect();
    let selection = SelectionSet::from_selections(b.view(), &input, 0, k).map_err(Error::other)?;
    let mut t = Timeline::new(
        r,
        KEY,
        b,
        Limits {
            groups: 1_000_000,
            steps: 1024,
            bytes: 1 << 30,
            ..Default::default()
        },
    )
    .map_err(Error::other)?;
    t.attach(
        VIEW,
        selection,
        Access {
            read: true,
            write: true,
            interact: true,
            ..Default::default()
        },
    )
    .map_err(Error::other)?;
    Ok(t)
}
fn input(t: &Timeline<'_>) -> Result<Input> {
    Ok(Input {
        view: VIEW,
        base: t.view(VIEW).map_err(Error::other)?.stamp(),
        source: Source::Keyboard,
        millis: 0,
    })
}
fn add(t: &mut Timeline<'_>, budget: &Budget) -> Result<()> {
    t.execute(
        input(t)?,
        Call {
            arg: Arg::Text("x"),
            ..Call::new("editor.text.insert")
        },
        budget,
    )
    .map_err(Error::other)?;
    Ok(())
}
fn pair(
    t: &mut Timeline<'_>,
    c: &Case<'_>,
    names: [&str; 2],
    n: usize,
    budget: &Budget,
) -> Result<()> {
    let pos = t.current();
    let len = t.snapshot().len_bytes();
    for (index, name) in names.iter().enumerate() {
        c.measure(name, n, 1, |_| {
            let do_undo = index == 0;
            if !do_undo {
                t.undo(input(t)?, budget).map_err(Error::other)?;
            }
            let request = input(t)?;
            let start = Instant::now();
            let event = if do_undo {
                t.undo(request, budget)
            } else {
                t.redo(request, budget)
            }
            .map_err(Error::other)?;
            let time = start.elapsed();
            check(!event.changes.is_empty() && (event.position != pos) == do_undo)?;
            if do_undo {
                t.redo(input(t)?, budget).map_err(Error::other)?;
            }
            check(t.current() == pos && t.snapshot().len_bytes() == len)?;
            Ok((time, event))
        })?;
    }
    Ok(())
}
fn durable(s: &mut File, size: u64) -> std::io::Result<()> {
    s.set_len(size)?;
    s.sync_all()
}
fn disk(t: &mut Timeline<'_>, c: &Case<'_>, n: usize) -> Result<()> {
    let path = |i| {
        std::env::temp_dir().join(format!(
            "axiom-bench-history-{}-{i}.tmp",
            std::process::id()
        ))
    };
    let create = |i| {
        let mut options = OpenOptions::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        options
            .read(true)
            .write(true)
            .create_new(true)
            .open(path(i))
    };
    let mut db = Store::open(t, [create(0)?, create(1)?], POLICY, durable).map_err(Error::other)?;
    c.measure("commit_sync", n, 1, |i| {
        let start = Instant::now();
        let status = db.commit(t, POLICY).map_err(Error::other)?;
        let time = start.elapsed();
        check(status.generation == i as u64 + 1)?;
        Ok((time, status))
    })?;
    println!("slots_bytes\t{}\t{}", c.size, db.status().bytes);
    drop(db);
    for i in 0..2 {
        std::fs::remove_file(path(i))?
    }
    Ok(())
}
fn scaling(r: &Registry, groups: usize, size: usize, smoke: bool, end: Instant) -> Result<()> {
    let budget = Budget::default();
    let mut t = setup(r, &"a".repeat(size), 1)?;
    let label = format!("groups_{groups}");
    let c = Case {
        kind: &label,
        size,
        end,
    };
    let n = if smoke { 3 } else { 100 };
    let slow = if smoke || groups >= 100_000 || size >= 10 << 20 {
        1
    } else if groups >= 10_000 {
        3
    } else {
        10
    };
    let start = Instant::now();
    for _ in 0..groups {
        check(Instant::now() < end)?;
        t.boundary();
        add(&mut t, &budget)?;
    }
    println!("populate_ns\t{groups}\t{}", start.elapsed().as_nanos());
    check(t.groups() == groups && t.snapshot().len_bytes() == size + groups)?;
    pair(&mut t, &c, ["undo", "redo"], n, &budget)?;
    let tip = t.current();
    let root = t.root();
    if groups <= 100_000 {
        c.measure("navigate_root", slow, groups, |_| {
            let start = Instant::now();
            t.navigate(input(&t)?, root, &budget)
                .map_err(Error::other)?;
            let time = start.elapsed();
            check(t.snapshot().len_bytes() == size)?;
            t.navigate(input(&t)?, tip, &budget).map_err(Error::other)?;
            check(t.snapshot().len_bytes() == size + groups)?;
            Ok((time, ()))
        })?;
    }
    c.measure("serialize", slow, 1, |_| {
        let start = Instant::now();
        let image = store::checkpoint(&t, POLICY).map_err(Error::other)?;
        Ok((start.elapsed(), image))
    })?;
    let image = store::checkpoint(&t, POLICY).map_err(Error::other)?;
    println!("retained\t{groups}\t{}\t{}", t.bytes(), image.len());
    if groups <= 100_000 {
        let expected = format!("{}{}", "x".repeat(groups), "a".repeat(size));
        c.measure("restore", slow, 1, |_| {
            let mut copy = setup(r, &expected, 1)?;
            let start = Instant::now();
            store::restore(&mut copy, POLICY, &image).map_err(Error::other)?;
            let time = start.elapsed();
            check(copy.groups() == groups && copy.current() == tip)?;
            Ok((time, copy))
        })?;
        drop(image);
        if size <= 10 << 20 {
            disk(&mut t, &c, slow)?
        }
    }
    let start = Instant::now();
    t.prune(tip).map_err(Error::other)?;
    let prune = start.elapsed();
    check(t.groups() == 0)?;
    let start = Instant::now();
    let compact = store::checkpoint(&t, POLICY).map_err(Error::other)?;
    println!(
        "compact\t{groups}\t{}\t{}\t{}",
        prune.as_nanos(),
        start.elapsed().as_nanos(),
        compact.len()
    );
    Ok(())
}
pub(crate) fn run(mode: &str) -> Result<()> {
    let end = Instant::now() + Duration::from_secs(600);
    let r = Registry::with_history().map_err(Error::other)?;
    let budget = Budget::default();
    println!(
        "AXIOM-HISTORY\t1\t{mode}\t{}\t{}\t{}\t{}\t{}",
        env!("BUILD_TARGET"),
        env!("BUILD_RUSTC"),
        env!("PROFILE_NAME"),
        env!("BUILD_REV"),
        env!("TREE")
    );
    println!("environment\t{:?}", platform::metadata());
    let smoke = mode == "smoke";
    let n = if smoke { 3 } else { 1000 };
    let c = Case {
        kind: "ascii",
        size: 10240,
        end,
    };
    let mut t = setup(&r, &"a".repeat(c.size), 1)?;
    c.measure("entry", n, 1, |i| {
        t.boundary();
        let start = Instant::now();
        add(&mut t, &budget)?;
        let time = start.elapsed();
        check(t.groups() == i + 1)?;
        Ok((time, ()))
    })?;
    let parent = t.current();
    c.measure("branch", n, 1, |_| {
        t.boundary();
        let start = Instant::now();
        add(&mut t, &budget)?;
        let time = start.elapsed();
        t.undo(input(&t)?, &budget).map_err(Error::other)?;
        check(t.current() == parent)?;
        Ok((time, ()))
    })?;
    c.measure("branches", n, n + 1, |_| {
        let start = Instant::now();
        let count = t.children(parent).map_err(Error::other)?.count();
        let time = start.elapsed();
        check(count == n + 1)?;
        Ok((time, ()))
    })?;
    for count in [8, 128, 512] {
        if smoke && count > 8 {
            continue;
        }
        let label = format!("typing_{count}");
        c.measure(&label, n.min(100), count, |_| {
            let mut doc = setup(&r, "", 1)?;
            let start = Instant::now();
            for _ in 0..count {
                add(&mut doc, &budget)?
            }
            let time = start.elapsed();
            check(doc.groups() == 1 && doc.snapshot().len_bytes() == count)?;
            Ok((time, doc))
        })?;
    }
    let text = "a".repeat(c.size);
    let mut grouped = setup(&r, &text, 1)?;
    for _ in 0..8 {
        add(&mut grouped, &budget)?
    }
    pair(
        &mut grouped,
        &c,
        ["group_undo", "group_redo"],
        n.min(100),
        &budget,
    )?;
    let mut multi = setup(&r, &text, 100)?;
    add(&mut multi, &budget)?;
    pair(
        &mut multi,
        &c,
        ["multi_undo", "multi_redo"],
        n.min(100),
        &budget,
    )?;
    let cases: &[(usize, usize)] = match mode {
        "smoke" => &[(100, 10240)],
        "stress" => &[(100, 100 << 20)],
        "million" => &[(1_000_000, 10240)],
        _ => &[
            (100, 10240),
            (1000, 102400),
            (10000, 1 << 20),
            (100000, 10 << 20),
        ],
    };
    for &(groups, size) in cases {
        scaling(&r, groups, size, smoke, end)?
    }
    println!("status\tpassed");
    Ok(())
}
