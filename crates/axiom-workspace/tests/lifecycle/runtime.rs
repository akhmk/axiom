use super::*;
use axiom_workspace::runtime::{Failure, Handle, Host, Limits, Receipt, Runtime, Trigger};
use std::{
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

type Test<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const WAIT: Duration = Duration::from_secs(15);
fn ready<T>(h: Handle<T>) -> Test<T> {
    Ok(h.wait(WAIT)?.ok_or("worker timeout")?.result?)
}
fn receipt(host: &mut Host<'_, '_>) -> runtime::Result<Receipt> {
    let start = Instant::now();
    while start.elapsed() < WAIT {
        if let Some(r) = host.poll(100)? {
            return Ok(r);
        }
        thread::yield_now()
    }
    Err(Failure::Timeout)
}
fn tick(host: &Host<'_, '_>, id: DocumentId, ms: u64) -> Result<Input> {
    Ok(Input {
        millis: ms,
        ..input(host.workspace(), id)?
    })
}
fn edit(host: &mut Host<'_, '_>, id: DocumentId, ms: u64, arg: Arg<'_>, name: &str) -> Test<()> {
    host.execute(
        id,
        tick(host, id, ms)?,
        Call {
            arg,
            ..Call::new(name)
        },
        &Budget::default(),
    )?;
    Ok(())
}
#[test]
fn editor_to_disk_to_recovered_session() -> Test<()> {
    #[cfg(unix)]
    let _no_launch = CHILD_LAUNCH.read().map_err(|_| Error::Config)?;
    let root = Dir::new()?;
    let private = Dir::new()?;
    let file = root.0.join("editor.rs");
    fs::write(&file, b"ab\r\n")?;
    let r = reg()?;
    let mut rt = Runtime::new(Limits::compact())?;
    let mut w = Workspace::new(&r, 10);
    let tree = w.add_root(G, &root.0, Rules::default())?;
    let vault = Vault::open(&private.0, 10, [10; 32], P)?;
    let mut h = rt.host(&mut w, Some(vault))?;
    let task = h.load(G, file.clone(), None, None)?;
    let loaded = task.wait(WAIT)?.ok_or("worker timeout")?.result?;
    assert_eq!(
        task.progress(),
        runtime::Progress {
            done: 8,
            total: Some(8)
        }
    );
    let id = h.install(G, loaded)?;
    edit(&mut h, id, 0, Arg::At(Byte(2)), "editor.multicursor.add")?;
    edit(&mut h, id, 1, Arg::Text("X"), "editor.text.insert")?;
    assert_eq!(text(h.workspace(), id)?, "XabX\r\n");
    edit(&mut h, id, 2, Arg::None, "editor.history.undo")?;
    assert_eq!(text(h.workspace(), id)?, "ab\r\n");
    edit(&mut h, id, 3, Arg::None, "editor.history.redo")?;
    assert_eq!(text(h.workspace(), id)?, "XabX\r\n");
    h.save(G, id, tick(&h, id, 4)?, None)?;
    assert!(matches!(
        h.save(G, id, tick(&h, id, 4)?, None),
        Err(Failure::Operation(Error::Busy))
    ));
    assert!(h.exclusive().is_err());
    edit(&mut h, id, 5, Arg::Text("Y"), "editor.text.insert")?;
    assert!(matches!(receipt(&mut h)?,Receipt::Saved(k,_) if k==id));
    assert_eq!(fs::read(&file)?, b"XabX\r\n");
    assert!(h.workspace().get(id)?.dirty());
    assert!(
        h.auto_save(G, id, tick(&h, id, 9)?, AutoSave::Idle(5), false)?
            .is_none()
    );
    assert!(
        h.auto_save(G, id, tick(&h, id, 10)?, AutoSave::Idle(5), false)?
            .is_some()
    );
    receipt(&mut h)?;
    assert_eq!(fs::read(&file)?, b"XYabXY\r\n");
    assert!(!h.workspace().get(id)?.dirty());
    let (send, recv) = mpsc::sync_channel(1);
    let (release, gate) = mpsc::sync_channel(1);
    let pending = h.prepare_insert(id, tick(&h, id, 11)?, 0, None, move |snapshot, ctx| {
        send.send(()).map_err(|_| Failure::Disconnected)?;
        gate.recv_timeout(WAIT).map_err(|_| Failure::Timeout)?;
        ctx.check()?;
        Ok(snapshot.chunks().collect())
    })?;
    recv.recv_timeout(WAIT)?;
    edit(&mut h, id, 12, Arg::Text("Z"), "editor.text.insert")?;
    release.send(())?;
    assert!(matches!(
        h.apply_insert(ready(pending)?, 0, &Budget::default()),
        Err(Failure::Stale)
    ));
    assert_eq!(rt.diagnostics().stale, 1);
    let due = Trigger::Timer(Thresholds {
        changes: 1,
        ..Thresholds::default()
    });
    let captured = h.workspace().get(id)?.history().snapshot().version();
    assert!(h.checkpoint(P, 12, 100, due)?.is_some());
    edit(&mut h, id, 13, Arg::Text("Q"), "editor.text.insert")?;
    assert!(matches!(receipt(&mut h)?,Receipt::Protected(p) if !p.shutdown));
    assert_eq!(h.workspace().get(id)?.protected_version(), Some(captured));
    assert!(h.checkpoint(P, 13, 101, due)?.is_some());
    receipt(&mut h)?;
    let expected = text(h.workspace(), id)?;
    let old = h.workspace().get(id)?.history().groups();
    assert_eq!(expected, "XYZQabXYZQ\r\n");
    h.hint(Route(tree, "editor.rs".into()), 20);
    assert!(h.reconcile(G, 69, false)?.is_none());
    let scan = h.reconcile(G, 70, false)?.ok_or("scan missing")?;
    assert!(h.reconcile(G, 71, false)?.is_none());
    assert_eq!(h.accept_scan(G, ready(scan)?)?, 1);
    // Interrupt without a final shutdown checkpoint, keeping the last acknowledged image.
    drop(h);
    drop(w);
    let mut vault = Vault::open(&private.0, 10, [10; 32], P)?;
    let (mut restored, issues) = vault.recover(&r, P, |_| true)?;
    assert!(issues.is_empty(), "{issues:?}");
    assert_eq!(text(&restored, id)?, expected);
    assert_eq!(restored.get(id)?.history().groups(), old);
    restored.policy(id, ViewId(1), G.access)?;
    let mut h = rt.host(&mut restored, Some(vault))?;
    edit(&mut h, id, 20, Arg::None, "editor.history.undo")?;
    assert_eq!(text(h.workspace(), id)?, "XYabXY\r\n");
    h.checkpoint(P, 21, 102, Trigger::Shutdown)?;
    assert!(matches!(receipt(&mut h)?,Receipt::Protected(p) if p.shutdown));
    drop(h);
    assert!(rt.shutdown(WAIT)?);
    let d = rt.diagnostics();
    assert_eq!((d.slots, d.bytes, d.running), (0, 0, [0; 3]));
    Ok(())
}
#[test]
fn authorization_overflow_and_persistence_failures() -> Test<()> {
    let tmp = Dir::new()?;
    let file = tmp.0.join("data");
    fs::write(&file, b"base")?;
    let r = reg()?;
    let mut w = Workspace::new(&r, 4);
    let root = w.add_root(G, &tmp.0, Rules::default())?;
    let id = w.open(G, &file, None)?;
    let mut rt = Runtime::new(Limits::compact())?;
    let dir = Dir::new()?;
    let vault = Vault::open(&dir.0, 4, [7; 32], P)?;
    let mut h = rt.host(&mut w, Some(vault))?;
    let denied = Grant {
        source: Source::Agent,
        ..G
    };
    assert!(h.load(denied, file.clone(), None, None).is_err());
    let result =
        ready(h.prepare_insert(id, tick(&h, id, 10)?, 9, None, |_, _| Ok("a".repeat(1024)))?)?;
    h.apply_insert(result, 9, &Budget::default())?;
    assert!(h.save(denied, id, tick(&h, id, 11)?, None).is_err());
    assert!(
        h.auto_save(G, id, tick(&h, id, 20)?, AutoSave::Off, true)?
            .is_none()
    );
    let timeout = Instant::now();
    assert!(matches!(
        h.save(G, id, tick(&h, id, 12)?, Some(timeout)),
        Err(Failure::Timeout)
    ));
    assert!(!h.workspace().get(id)?.saving());
    assert!(
        h.checkpoint(P, 5009, 1, Trigger::Timer(Thresholds::default()))?
            .is_none()
    );
    h.checkpoint(
        Privacy { bytes: 1024, ..P },
        5010,
        1,
        Trigger::Timer(Thresholds::default()),
    )?;
    assert!(matches!(
        receipt(&mut h),
        Err(Failure::Operation(Error::Limit))
    ));
    assert!(h.workspace().get(id)?.protected_version().is_none());
    assert!(
        h.checkpoint(P, 5011, 1, Trigger::Timer(Thresholds::default()))?
            .is_some()
    );
    receipt(&mut h)?;
    fs::write(&file, b"external")?;
    h.save(G, id, tick(&h, id, 12)?, None)?;
    assert!(matches!(
        receipt(&mut h),
        Err(Failure::Operation(Error::Conflict))
    ));
    assert_eq!(fs::read(&file)?, b"external");
    for i in 0..5000 {
        h.hint(Route(root, format!("file-{i}").into()), 10)
    }
    rt.pressure(true);
    assert!(matches!(h.reconcile(G, 11, false), Err(Failure::Memory)));
    rt.pressure(false);
    let scan = ready(h.reconcile(G, 12, false)?.ok_or("lost overflow")?)?;
    h.accept_scan(G, scan)?;
    assert_eq!(h.workspace().get(id)?.external(), External::Changed);
    assert!(
        h.auto_save(G, id, tick(&h, id, 99)?, AutoSave::Lifecycle, true)?
            .is_none()
    );
    let plan =
        ready(h.prepare_insert(id, tick(&h, id, 101)?, 9, None, |_, _| Ok("denied".into()))?)?;
    h.exclusive()?.policy(id, ViewId(1), Access::default())?;
    assert!(matches!(
        h.apply_insert(plan, 9, &Budget::default()),
        Err(Failure::Stale)
    ));
    assert!(
        h.prepare_insert(id, tick(&h, id, 102)?, 9, None, |_, _| Ok(String::new()))
            .is_err()
    );
    drop(h);
    assert!(rt.shutdown(WAIT)?);
    Ok(())
}

#[test]
fn asynchronous_save_as_binds_only_the_written_generation() -> Test<()> {
    let dir = Dir::new()?;
    let r = reg()?;
    let mut rt = Runtime::new(Limits::compact())?;
    let mut w = Workspace::new(&r, 12);
    let id = w.new_document(G, 0)?;
    let mut h = rt.host(&mut w, None)?;
    edit(&mut h, id, 1, Arg::Text("first"), "editor.text.insert")?;
    let path = dir.0.join("draft.txt");
    h.save_as_new(G, id, tick(&h, id, 2)?, &path)?;
    edit(&mut h, id, 3, Arg::Text(" second"), "editor.text.insert")?;
    assert!(matches!(receipt(&mut h)?, Receipt::Saved(k,_) if k==id));
    assert_eq!(fs::read(&path)?, b"first");
    assert!(h.workspace().get(id)?.dirty());
    assert_eq!(h.workspace().get(id)?.path(), Some(path.as_path()));
    let other = dir.0.join("existing.txt");
    fs::write(&other, b"unrelated")?;
    if h.save_as_new(G, id, tick(&h, id, 101)?, &other).is_ok() {
        assert!(receipt(&mut h).is_err())
    }
    assert_eq!(fs::read(other)?, b"unrelated");
    assert_eq!(h.workspace().get(id)?.path(), Some(path.as_path()));
    assert!(h.workspace().get(id)?.dirty());
    drop(h);
    assert!(rt.shutdown(WAIT)?);
    Ok(())
}
