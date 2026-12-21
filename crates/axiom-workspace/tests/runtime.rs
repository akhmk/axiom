//! Deterministic gates with real workers. No fixed sleeps or real project inputs.
use axiom_workspace::{DocumentId, runtime::*};
#[cfg(unix)]
use libc as _;
use proptest::{
    prelude::*,
    test_runner::{Config, RngSeed},
};
use std::{
    collections::BTreeSet,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
#[cfg(windows)]
use winapi_util as _;
use {axiom_core as _, chacha20poly1305 as _, fs2 as _, getrandom as _, sha2 as _, zeroize as _};
const MAX: Duration = Duration::from_secs(10);
fn take<T>(h: &Handle<T>) -> Result<T> {
    let report = h.wait(MAX)?.ok_or(Failure::Timeout)?;
    assert_eq!(report.id, h.id());
    assert_eq!(h.state(), State::Finished);
    assert!(matches!(h.poll(), Err(Failure::Disconnected)));
    report.result
}
fn block(rt: &Runtime, r: Request) -> Result<(Handle<()>, mpsc::SyncSender<()>)> {
    let (ready, started) = mpsc::sync_channel(1);
    let (release, gate) = mpsc::sync_channel(1);
    let h = rt.cpu(r, move |ctx| {
        ctx.progress(1, Some(2));
        ready.send(()).map_err(|_| Failure::Disconnected)?;
        gate.recv_timeout(MAX).map_err(|_| Failure::Timeout)?;
        ctx.check()
    })?;
    started.recv_timeout(MAX).map_err(|_| Failure::Timeout)?;
    Ok((h, release))
}
#[test]
fn priorities_supersession_backpressure_and_fair_release() -> Result<()> {
    let mut rt = Runtime::new(Limits::compact())?;
    let s = rt.open(10)?;
    let mut r = Request::new(s, Priority::User);
    r.bytes = 1024;
    let (h, gate) = block(&rt, r)?;
    assert_eq!(
        h.progress(),
        Progress {
            done: 1,
            total: Some(2)
        }
    );
    let (tx, rx) = mpsc::sync_channel(3);
    let schedule = |r: Request, i| {
        let tx = tx.clone();
        rt.cpu(r, move |_| {
            tx.send(i).map_err(|_| Failure::Disconnected)?;
            Ok(i)
        })
    };
    r.latest = Some(Key(1));
    r.priority = Priority::Maintenance;
    let old = schedule(r, 1)?;
    let newest = schedule(r, 2)?;
    assert_eq!(take(&old), Err(Failure::Cancelled));
    r.latest = None;
    r.priority = Priority::Interactive;
    let urgent = schedule(r, 3)?;
    assert_eq!(rt.diagnostics().queued, 2);
    assert_eq!(rt.usage(s)?, (3, 3072, 0));
    let mut tasks = vec![];
    for _ in 0..4 {
        tasks.push(rt.cpu(r, |_| Ok(()))?)
    }
    assert!(matches!(rt.cpu(r, |_| Ok(())), Err(Failure::Full)));
    gate.send(()).map_err(|_| Failure::Disconnected)?;
    take(&h)?;
    assert_eq!(take(&urgent)?, 3);
    assert_eq!(take(&newest)?, 2);
    assert_eq!(rx.try_iter().collect::<Vec<_>>(), [3, 2]);
    for task in tasks {
        take(&task)?
    }
    assert_eq!(rt.usage(s)?, (0, 0, 0));
    assert!(rt.shutdown(MAX)?);
    Ok(())
}
#[test]
fn nested_cancellation_deadlines_and_isolation() -> Result<()> {
    let mut rt = Runtime::new(Limits::compact())?;
    let s = rt.open(1)?;
    let other = rt.open(2)?;
    let mut r = Request::new(s, Priority::User);
    r.document = Some(DocumentId(1));
    r.group = Some(Group(15));
    let (h, gate) = block(&rt, r)?;
    r.parent = Some(h.id());
    let c = rt.cpu(r, |_| Ok(()))?;
    r.scope = other;
    assert!(matches!(rt.read(r, |_| Ok(())), Err(Failure::Owner)));
    assert!(h.cancel());
    assert_eq!(c.state(), State::Cancelling);
    r.scope = s;
    assert!(rt.cpu(r, |_| Ok(())).is_err());
    gate.send(()).map_err(|_| Failure::Disconnected)?;
    assert_eq!(take(&h), Err(Failure::Cancelled));
    assert_eq!(take(&c), Err(Failure::Cancelled));
    r.parent = None;
    r.deadline = Some(Instant::now());
    assert!(matches!(rt.cpu(r, |_| Ok(())), Err(Failure::Timeout)));
    r.deadline = None;
    let (blocked, gate) = block(&rt, r)?;
    let pending = rt.cpu(r, |_| Ok(()))?;
    assert_eq!(rt.cancel_group(other, Group(15)), 0);
    assert_eq!(rt.cancel_document(s, DocumentId(1)), 2);
    rt.close(s)?;
    assert!(matches!(rt.cpu(r, |_| Ok(())), Err(Failure::Owner)));
    r.scope = other;
    assert_eq!(take(&rt.read(r, |_| Ok(9))?)?, 9);
    assert!(!rt.shutdown(Duration::ZERO)?);
    assert!(matches!(rt.cpu(r, |_| Ok(())), Err(Failure::Stopping)));
    gate.send(()).map_err(|_| Failure::Disconnected)?;
    assert!(rt.shutdown(MAX)?);
    assert_eq!(take(&blocked), Err(Failure::Cancelled));
    assert_eq!(take(&pending), Err(Failure::Cancelled));
    assert_eq!(rt.diagnostics().slots, 0);
    Ok(())
}
#[test]
fn worker_faults_pressure_and_disconnect() -> Result<()> {
    let mut rt = Runtime::new(Limits::compact())?;
    let s = rt.open(1)?;
    let mut r = Request::new(s, Priority::Background);
    rt.pressure(true);
    assert!(matches!(rt.cpu(r, |_| Ok(())), Err(Failure::Memory)));
    rt.pressure(false);
    r.bytes = usize::MAX;
    assert!(matches!(rt.cpu(r, |_| Ok(())), Err(Failure::Memory)));
    r.bytes = 256;
    let h = rt.cpu(r, |_| -> Result<()> { panic!("synthetic worker failure") })?;
    assert_eq!(take(&h), Err(Failure::Worker));
    let (h, gate) = block(&rt, r)?;
    drop(h);
    gate.send(()).map_err(|_| Failure::Disconnected)?;
    take(&rt.cpu(r, |_| Ok(()))?)?;
    assert!(rt.shutdown(MAX)?);
    let d = rt.diagnostics();
    assert_eq!((d.abandoned, d.failed, d.rejected, d.bytes), (1, 1, 2, 0));
    Ok(())
}
#[test]
fn concurrent_shutdown_and_admission() -> Result<()> {
    let mut rt = Runtime::new(Limits::compact())?;
    let r = Request::new(rt.open(1)?, Priority::User);
    thread::scope(|scope| {
        let rt = &rt;
        for _ in 0..4 {
            scope.spawn(move || {
                for _ in 0..128 {
                    match rt.cpu(r, |c| c.check()) {
                        Ok(h) => assert!(matches!(take(&h), Ok(()) | Err(Failure::Cancelled))),
                        Err(Failure::Full | Failure::Stopping) => (),
                        _ => panic!("unexpected admission outcome"),
                    }
                }
            });
        }
        rt.stop()
    });
    assert!(rt.shutdown(MAX)?);
    assert_eq!(rt.diagnostics().slots, 0);
    Ok(())
}
fn sequence(data: &[u8]) -> Result<()> {
    let mut rt = Runtime::new(Limits::compact())?;
    let mut r = Request::new(rt.open(1)?, Priority::User);
    let mut ids = BTreeSet::new();
    let mut pending = Vec::new();
    let mut count = 0;
    for &v in data {
        r.bytes = usize::from(v);
        r.group = Some(Group(u64::from(v % 3)));
        match v % 6 {
            0 => {
                rt.cancel_group(r.scope, r.group.ok_or(Failure::Invalid)?);
            }
            1 => {
                if let Some(h) = pending.pop() {
                    assert!(matches!(take(&h), Ok(()) | Err(Failure::Cancelled)))
                }
            }
            _ => match rt.cpu(r, |ctx| ctx.check()) {
                Ok(h) => {
                    assert!(ids.insert(h.id()));
                    if v % 2 == 0 {
                        h.cancel();
                    }
                    pending.push(h);
                    count += 1;
                }
                Err(Failure::Full) => (),
                Err(e) => return Err(e),
            },
        }
        assert!(rt.diagnostics().slots <= 7)
    }
    for h in pending {
        assert!(matches!(take(&h), Ok(()) | Err(Failure::Cancelled)))
    }
    assert!(rt.shutdown(MAX)?);
    let d = rt.diagnostics();
    assert_eq!(d.completed + d.cancelled, count);
    assert_eq!((d.bytes, d.slots, d.queued, d.running), (0, 0, 0, [0; 3]));
    Ok(())
}
#[test]
fn consumed_before_producer_disconnects() -> Result<()> {
    // Synthetic reproducer from proptest seed db40a9101aa2216c.
    sequence(&[
        237, 102, 20, 98, 45, 97, 137, 71, 90, 194, 63, 23, 153, 231, 28, 99, 93, 243, 34, 136,
        255, 78, 199, 13, 122, 5, 66, 247, 160, 168, 151, 198, 155, 168, 81, 227, 43, 21, 56, 41,
        230, 246, 14, 27, 217, 19, 126, 197, 243, 138, 29, 121, 171, 123, 84, 220, 108, 202, 32,
        251, 170, 140, 226, 214, 67, 64, 94, 183, 213, 218, 199, 54, 235, 253, 9, 248, 56, 255, 47,
        99, 44,
    ])
}
proptest! {
    #![proptest_config(Config{cases:64,rng_seed:RngSeed::Fixed(1010),..Config::default()})]
    #[test]
    fn interleavings(data in prop::collection::vec(any::<u8>(),1..100)){sequence(&data)?;}
}
#[test]
#[ignore = "opt-in bounded scheduler stress"]
fn stress() -> Result<()> {
    let mut rt = Runtime::new(Limits {
        slots: 2048,
        per_workspace: 1025,
        ..Limits::default()
    })?;
    let a = rt.open(1)?;
    let b = rt.open(2)?;
    let mut count = 0;
    for _ in 0..10 {
        let mut batch = Vec::new();
        for i in 0..1000 {
            let r = Request::new(
                if i % 2 == 0 { a } else { b },
                if i % 3 == 0 {
                    Priority::User
                } else {
                    Priority::Background
                },
            );
            let h = rt.cpu(r, |ctx| ctx.check())?;
            if i % 5 == 0 {
                h.cancel();
            }
            batch.push(h);
            count += 1;
        }
        for h in batch {
            assert!(matches!(take(&h), Ok(()) | Err(Failure::Cancelled)))
        }
    }
    assert!(rt.shutdown(MAX)?);
    let d = rt.diagnostics();
    assert_eq!(d.completed + d.cancelled, count);
    assert_eq!(d.slots, 0);
    Ok(())
}
