//! Bounded, local workloads. Record the host command path separately from queue timings.
use crate::{
    buffer::Case,
    platform, stats,
    workspace::{G, Temp},
};
use axiom_core::{
    command::{Arg, Budget, Call, Registry},
    history::Input,
};
use axiom_workspace::{
    DocumentId, Privacy, Vault, ViewId, Workspace,
    runtime::{Failure, Handle, Host, Limits, Priority, Request, Runtime, Trigger},
};
use std::{
    fs,
    hint::black_box,
    io::{Error, Result},
    sync::mpsc,
    time::{Duration, Instant},
};
const WAIT: Duration = Duration::from_secs(15);
fn check(ok: bool) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Error::other("runtime fixture mismatch"))
    }
}
fn report<T>(h: &Handle<T>) -> Result<axiom_workspace::runtime::Report<T>> {
    h.wait(WAIT)
        .map_err(Error::other)?
        .ok_or(Error::other("runtime stalled"))
}
fn ns(t: Duration) -> u64 {
    t.as_nanos().min(u128::from(u64::MAX)) as u64
}
fn samples(n: usize, name: &str, v: &[u64]) -> Result<()> {
    let s = stats::summarize(v)?;
    let q = |p: Option<u64>| p.map_or("NA".into(), |n| n.to_string());
    println!(
        "summary\tjobs\t{n}\t{name}\t{}\t{}\t{}\t{}",
        s.n,
        s.median,
        q(s.p95),
        q(s.p99)
    );
    println!("raw_ns\t{name}\t{v:?}");
    Ok(())
}
fn batch(rt: &Runtime, n: usize, end: Instant) -> Result<()> {
    let s = rt.open(1).map_err(Error::other)?;
    let mut columns: [Vec<u64>; 5] = std::array::from_fn(|_| Vec::with_capacity(n));
    let start = Instant::now();
    let mut jobs = Vec::with_capacity(16);
    let mut max_charge = 0;
    for i in 0..n {
        let mut r = Request::new(
            s,
            if i % 4 == 0 {
                Priority::Interactive
            } else {
                Priority::Background
            },
        );
        r.bytes = 1024;
        let t = Instant::now();
        let h = rt
            .cpu(r, move |c| {
                let a = Instant::now();
                for j in 1..=16 {
                    c.progress(j, Some(16))
                }
                Ok((i, a.elapsed()))
            })
            .map_err(Error::other)?;
        columns[0].push(ns(t.elapsed()));
        jobs.push((t, i, h));
        if jobs.len() == 16 || i + 1 == n {
            check(Instant::now() < end)?;
            max_charge = max_charge.max(rt.diagnostics().bytes);
            for (sent, index, h) in jobs.drain(..) {
                let v = report(&h)?;
                let (got, time) = v.result.map_err(Error::other)?;
                check(got == index && v.id == h.id() && h.progress().done == 16)?;
                columns[1].push(ns(v.queued));
                columns[2].push(ns(v.elapsed));
                columns[3].push(ns(sent.elapsed()));
                columns[4].push(ns(time));
            }
        }
    }
    let elapsed = start.elapsed();
    check(rt.usage(s).map_err(Error::other)?.0 == 0)?;
    rt.close(s).map_err(Error::other)?;
    println!(
        "throughput\t{n}\t{}\t{}\t{max_charge}",
        ns(elapsed),
        n as f64 / elapsed.as_secs_f64()
    );
    for (k, v) in ["admit", "queue", "work", "delivery", "progress16"]
        .into_iter()
        .zip(columns)
    {
        samples(n, k, &v)?;
    }
    Ok(())
}
fn input(h: &Host<'_, '_>, id: DocumentId, ms: u64) -> Result<Input> {
    Ok(Input {
        millis: ms,
        source: G.source,
        view: ViewId(1),
        base: h
            .workspace()
            .get(id)
            .map_err(Error::other)?
            .history()
            .view(ViewId(1))
            .map_err(Error::other)?
            .stamp(),
    })
}
fn contend(label: &str, n: usize, end: Instant, reg: &Registry) -> Result<()> {
    let limits = if label == "compact" {
        Limits::compact()
    } else {
        Limits::default()
    };
    let mut rt = Runtime::new(limits).map_err(Error::other)?;
    let tmp = Temp::new()?;
    let private = Temp::new()?;
    let file = tmp.0.join("work");
    fs::write(&file, vec![b'x'; 64 << 10])?;
    let mut w = Workspace::new(reg, 2);
    let id = w.open(G, &file, None).map_err(Error::other)?;
    let policy = Privacy {
        enabled: true,
        private: true,
        history: true,
        bytes: 8 << 20,
    };
    let vault = Vault::open(&private.0, 2, [2; 32], policy).map_err(Error::other)?;
    let mut host = rt.host(&mut w, Some(vault)).map_err(Error::other)?;
    let scope = host.scope();
    let mut load = Vec::new();
    let mut parked = vec![];
    let start = Instant::now();
    if label != "idle" {
        let count = if label == "moderate" {
            1
        } else {
            limits.cpu.saturating_sub(1).max(1)
        };
        let (tx, rx) = mpsc::sync_channel(32);
        let mut r = Request::new(scope, Priority::Background);
        r.bytes = 64 << 10;
        let until = Instant::now() + WAIT;
        for _ in 0..count {
            let ready = tx.clone();
            let data = vec![1u8; 64 << 10];
            load.push(
                rt.cpu(r, move |ctx| {
                    ready.send(()).map_err(|_| Failure::Disconnected)?;
                    while Instant::now() < until {
                        ctx.check()?;
                        black_box(black_box(&data).iter().map(|x| u64::from(*x)).sum::<u64>());
                    }
                    Err::<(), _>(Failure::Timeout)
                })
                .map_err(Error::other)?,
            );
        }
        let path = file.clone();
        load.push(
            rt.read(r, move |ctx| {
                tx.send(()).map_err(|_| Failure::Disconnected)?;
                while Instant::now() < until {
                    ctx.check()?;
                    let b = fs::read(&path).map_err(axiom_workspace::Error::from)?;
                    if b.len() != 64 << 10 {
                        return Err(Failure::Invalid);
                    }
                }
                Err(Failure::Timeout)
            })
            .map_err(Error::other)?,
        );
        for _ in 0..load.len() {
            rx.recv_timeout(WAIT).map_err(Error::other)?
        }
        host.checkpoint(policy, 0, 1, Trigger::Explicit)
            .map_err(Error::other)?;
        if label == "saturated" {
            loop {
                match rt.cpu(r, |ctx| ctx.check()) {
                    Ok(h) => parked.push(h),
                    Err(Failure::Full) => break,
                    Err(e) => return Err(Error::other(e)),
                }
            }
        }
    }
    let budget = Budget::default();
    let case = Case {
        kind: label,
        size: n,
        end,
    };
    case.measure("foreground", n, 1, |i| {
        let captured = input(&host, id, i as u64)?;
        let t = Instant::now();
        let out = host
            .execute(
                id,
                captured,
                Call {
                    arg: Arg::Text("a"),
                    ..Call::new("editor.text.insert")
                },
                &budget,
            )
            .map_err(Error::other)?;
        let dt = t.elapsed();
        check(out.changes.len() == 1)?;
        Ok((dt, out))
    })?;
    check(
        host.workspace()
            .get(id)
            .map_err(Error::other)?
            .history()
            .snapshot()
            .len_bytes()
            == (64 << 10) + n + 1,
    )?;
    for h in &parked {
        h.cancel();
    }
    for h in &load {
        h.cancel();
    }
    for h in load {
        check(matches!(report(&h)?.result, Err(Failure::Cancelled)))?
    }
    for h in parked {
        check(matches!(
            report(&h)?.result,
            Ok(()) | Err(Failure::Cancelled)
        ))?
    }
    while host.busy() {
        host.poll(5000).map_err(Error::other)?;
        check(start.elapsed() < WAIT)?;
        std::thread::yield_now();
    }
    println!(
        "contention\t{label}\t{}\t{:?}",
        ns(start.elapsed()),
        rt.diagnostics()
    );
    if label == "idle" {
        case.measure("async_insert", n.min(1000), 1, |i| {
            let input = input(&host, id, i as u64 + 10000)?;
            let start = Instant::now();
            let h = host
                .prepare_insert(id, input, 1, None, |snap, ctx| {
                    ctx.check()?;
                    Ok(snap.chunks().take(1).flat_map(str::chars).take(1).collect())
                })
                .map_err(Error::other)?;
            let out = host
                .apply_insert(report(&h)?.result.map_err(Error::other)?, 1, &budget)
                .map_err(Error::other)?;
            Ok((start.elapsed(), out))
        })?;
    }
    drop(host);
    check(rt.shutdown(WAIT).map_err(Error::other)? && rt.diagnostics().slots == 0)
}
pub(crate) fn run(mode: &str) -> Result<()> {
    let end = Instant::now() + Duration::from_secs(600);
    let smoke = mode == "smoke";
    println!(
        "AXIOM-RUNTIME\t1\t{mode}\t{}\t{}\t{}\t{}\t{}",
        env!("BUILD_TARGET"),
        env!("BUILD_RUSTC"),
        env!("PROFILE_NAME"),
        env!("BUILD_REV"),
        env!("TREE")
    );
    println!("environment\t{:?}", platform::metadata());
    let snapshot = || platform::snapshot(std::process::id(), Instant::now() + WAIT);
    println!("initial\t{:?}", snapshot()?);
    let limits = Limits::default();
    let lifecycle = Case {
        kind: "pool",
        size: limits.cpu,
        end,
    };
    lifecycle.measure("start", if smoke { 2 } else { 100 }, 1, |_| {
        let start = Instant::now();
        let mut rt = Runtime::new(limits).map_err(Error::other)?;
        let t = start.elapsed();
        check(rt.shutdown(WAIT).map_err(Error::other)?)?;
        Ok((t, ()))
    })?;
    lifecycle.measure("shutdown", if smoke { 2 } else { 100 }, 1, |_| {
        let mut rt = Runtime::new(limits).map_err(Error::other)?;
        let start = Instant::now();
        check(rt.shutdown(WAIT).map_err(Error::other)?)?;
        Ok((start.elapsed(), ()))
    })?;
    let mut rt = Runtime::new(limits).map_err(Error::other)?;
    let counts: &[usize] = match mode {
        "smoke" => &[100],
        "stress" => &[100000],
        _ => &[100, 1000, 10000],
    };
    for &n in counts {
        batch(&rt, n, end)?
    }
    let s = rt.open(3).map_err(Error::other)?;
    let r = Request::new(s, Priority::User);
    lifecycle.measure("cancel", if smoke { 3 } else { 1000 }, 1, |_| {
        let (tx, rx) = mpsc::sync_channel(1);
        let (go, release) = mpsc::sync_channel(1);
        let h = rt
            .cpu(r, move |ctx| {
                tx.send(()).map_err(|_| Failure::Disconnected)?;
                release.recv_timeout(WAIT).map_err(|_| Failure::Timeout)?;
                ctx.check()
            })
            .map_err(Error::other)?;
        rx.recv_timeout(WAIT).map_err(Error::other)?;
        let t = Instant::now();
        check(h.cancel())?;
        go.send(()).map_err(Error::other)?;
        check(matches!(report(&h)?.result, Err(Failure::Cancelled)))?;
        Ok((t.elapsed(), ()))
    })?;
    check(rt.shutdown(WAIT).map_err(Error::other)?)?;
    println!("batch_resources\t{:?}\t{:?}", snapshot()?, rt.diagnostics());
    let reg = Registry::with_workspace().map_err(Error::other)?;
    for label in ["idle", "moderate", "heavy", "saturated", "compact"] {
        contend(label, if smoke { 10 } else { 1000 }, end, &reg)?
    }
    println!("final\t{:?}", snapshot()?);
    println!("status\tpassed");
    Ok(())
}
