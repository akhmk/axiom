//! Bounded recovery, interrupted commit and real local file tests.
use axiom_core::{
    Byte, TextBuffer,
    command::{Access, Arg, Budget, Call, Registry, Source},
    cursor::SelectionSet,
    history::{store::*, *},
};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Cursor, Write},
    process::Command,
};
use {proptest as _, ropey as _, unicode_segmentation as _};
const KEY: Key = Key {
    workspace: 1,
    document: 2,
    history: 3,
};
const V: ViewId = ViewId(1);
#[test]
fn frozen_graph_survives_typing_growth_and_pruning() -> Result<()> {
    let r = Registry::with_history()?;
    let mut t = setup(&r, "", KEY)?;
    let type_one = |t: &mut Timeline<'_>, s: &str| {
        t.execute(
            input(t)?,
            Call {
                arg: Arg::Text(s),
                ..Call::new("editor.text.insert")
            },
            &Budget::default(),
        )
    };
    for _ in 0..5 {
        type_one(&mut t, "a")?;
    }
    let prior = checkpoint(&t, OK)?;
    let image = Frozen::capture(&t, OK)?;
    type_one(&mut t, "b")?;
    assert_eq!(t.groups(), 1);
    t.validate()?;
    t.clear();
    assert_eq!(image.encode(OK)?, prior);
    assert!(matches!(
        image.encode(Policy::default()),
        Err(Fault::Disabled)
    ));
    let mut restored = setup(&r, "aaaaa", KEY)?;
    restore(&mut restored, OK, &prior)?;
    restored.validate()
}
#[test]
fn continuous_input_retry_and_acknowledged_expiry() -> Result<()> {
    use std::time::Duration;
    let r = Registry::with_history()?;
    let mut t = setup(&r, "original", KEY)?;
    let mut s = Store::open(&mut t, [Mem::default(), Mem::default()], OK, sync)?;
    let mut timer = Schedule::default();
    let limits = Thresholds::default();
    for ms in [90, 3000, 5089] {
        add(&mut t, "a")?;
        timer.changed(ms, 1);
        assert!(!timer.due(ms, limits, false));
    }
    assert_eq!(
        timer.tick(5090, limits, false, || Err::<(), _>(Fault::Disabled)),
        Err(Fault::Disabled)
    );
    assert!(
        timer
            .tick(5091, limits, false, || s.commit(&t, OK))?
            .is_some()
    );
    assert!(!timer.due(99999, limits, true));
    timer.changed(9000, 1 << 20);
    assert!(
        timer
            .tick(9000, limits, false, || s.commit(&t, OK))?
            .is_some()
    );
    drop(t);
    let day = Duration::from_secs(86400);
    assert!(!s.expire_closed(day, day, false)?);
    assert!(!s.expire_closed(Duration::ZERO, day, true)?);
    assert!(s.expire_closed(day, day, true)?);
    assert!(s.disable().iter().all(|slot| slot.get_ref().is_empty()));
    Ok(())
}
const OK: Policy = Policy {
    enabled: true,
    workspace: true,
    document: true,
    protected: true,
    bytes: 4 << 20,
};
type Mem = Cursor<Vec<u8>>;
fn sync(s: &mut Mem, n: u64) -> io::Result<()> {
    s.get_mut().truncate(n as usize);
    s.flush()
}
fn fail(_: &mut Mem, _: u64) -> io::Result<()> {
    Err(io::ErrorKind::StorageFull.into())
}
fn setup<'a>(r: &'a Registry, s: &str, key: Key) -> Result<Timeline<'a>> {
    let mut t = Timeline::new(r, key, TextBuffer::from_text(s)?, Limits::default())?;
    t.attach(
        V,
        SelectionSet::new(t.snapshot(), Byte(0))?,
        Access {
            read: true,
            write: true,
            interact: true,
            ..Default::default()
        },
    )?;
    Ok(t)
}
fn input(t: &Timeline<'_>) -> Result<Input> {
    Ok(Input {
        view: V,
        base: t.view(V)?.stamp(),
        source: Source::Keyboard,
        millis: 0,
    })
}
fn add(t: &mut Timeline<'_>, s: &str) -> Result<NodeId> {
    t.boundary();
    Ok(t.execute(
        input(t)?,
        Call {
            arg: Arg::Text(s),
            ..Call::new("editor.text.insert")
        },
        &Budget::default(),
    )?
    .position)
}
#[test]
fn checkpoint_identity_branches_corruption_and_quotas() -> Result<()> {
    let r = Registry::with_history()?;
    let mut a = setup(&r, "\r\n", KEY)?;
    let b = Budget::default();
    let root = a.root();
    let left = add(&mut a, "👩🏽‍💻")?;
    a.undo(input(&a)?, &b)?;
    let right = add(&mut a, "Ж")?;
    for p in [
        Policy::default(),
        Policy {
            workspace: false,
            ..OK
        },
        Policy {
            protected: false,
            ..OK
        },
        Policy {
            document: false,
            ..OK
        },
    ] {
        assert_eq!(checkpoint(&a, p).err(), Some(Fault::Disabled))
    }
    assert_eq!(
        checkpoint(&a, Policy { bytes: 256, ..OK }).err(),
        Some(Fault::Limit)
    );
    let bytes = checkpoint(&a, OK)?;
    let mut other = setup(
        &r,
        "Ж\r\n",
        Key {
            workspace: 2,
            ..KEY
        },
    )?;
    assert_eq!(restore(&mut other, OK, &bytes), Err(Fault::Identity));
    let mut external = setup(&r, "unrelated", KEY)?;
    assert_eq!(restore(&mut external, OK, &bytes), Err(Fault::Conflict));
    assert_eq!(
        external.snapshot().chunks().collect::<String>(),
        "unrelated"
    );
    let mut reopened = setup(&r, "Ж\r\n", KEY)?;
    let stamp = reopened.view(V)?.stamp();
    for n in 0..bytes.len() {
        assert!(restore(&mut reopened, OK, &bytes[..n]).is_err())
    }
    let mut changed = bytes.clone();
    changed[7] = b'9';
    assert_eq!(restore(&mut reopened, OK, &changed), Err(Fault::Schema));
    changed = bytes.clone();
    changed[127] ^= 42;
    assert_eq!(restore(&mut reopened, OK, &changed), Err(Fault::Corrupt));
    assert_eq!(reopened.view(V)?.stamp(), stamp);
    restore(&mut reopened, OK, &bytes)?;
    assert_ne!(reopened.view(V)?.stamp(), stamp);
    assert_eq!(reopened.children(root)?.collect::<Vec<_>>(), [left, right]);
    reopened.navigate(input(&reopened)?, left, &b)?;
    assert_eq!(reopened.snapshot().chunks().collect::<String>(), "👩🏽‍💻\r\n");
    reopened.validate()
}
#[test]
fn failed_flush_blocks_retry_and_keeps_previous_slot() -> Result<()> {
    let r = Registry::with_history()?;
    let mut a = setup(&r, "", KEY)?;
    let mut store = Store::open(&mut a, [Mem::default(), Mem::default()], OK, sync)?;
    add(&mut a, "x")?;
    store.commit(&a, OK)?;
    let [first, second] = store.disable();
    let bytes = first.get_ref().clone();
    let mut b = setup(&r, "x", KEY)?;
    let mut store = Store::open(&mut b, [first, second], OK, fail)?;
    add(&mut b, "y")?;
    b.prune(b.current())?;
    assert_eq!(
        store.commit(&b, OK),
        Err(Fault::Storage(io::ErrorKind::StorageFull))
    );
    assert_eq!(store.commit(&b, OK), Err(Fault::Conflict));
    let [first, mut damaged] = store.disable();
    assert_eq!(*first.get_ref(), bytes);
    damaged.get_mut().truncate(12);
    let mut c = setup(&r, "x", KEY)?;
    let mut restored = Store::open(&mut c, [first, damaged], OK, sync)?;
    assert_eq!(restored.status().recovery, Recovery::DamagedSibling);
    assert_eq!(restored.commit(&c, OK), Err(Fault::Conflict));
    restored.allow_repair();
    assert_eq!(
        restored.commit(
            &c,
            Policy {
                enabled: false,
                ..OK
            }
        ),
        Err(Fault::Disabled)
    );
    assert_eq!(restored.commit(&c, OK)?.generation, 2);
    assert!(restored.erase()?.iter().all(|s| s.get_ref().is_empty()));
    assert_eq!(c.snapshot().chunks().collect::<String>(), "x");
    Ok(())
}
fn durable(s: &mut File, size: u64) -> io::Result<()> {
    s.set_len(size)?;
    s.sync_all()
}
fn scratch(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("axiom-history-{}-{name}", std::process::id()))
}
fn create(p: &std::path::Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.read(true).write(true).create_new(true).open(p)
}
#[test]
fn interrupted_file_commit() -> Result<()> {
    let r = Registry::with_history()?;
    if let Ok(token) = std::env::var("AXIOM_SYNTHETIC_CHILD") {
        // The child can only create a new disposable file with a numeric suffix.
        let pid = token.parse::<u32>().map_err(|_| Fault::Identity)?;
        let path = std::env::temp_dir().join(format!("axiom-history-{pid}-second"));
        let mut s = create(&path)?;
        let mut t = setup(&r, "", KEY)?;
        add(&mut t, "x")?;
        add(&mut t, "y")?;
        let record = checkpoint(&t, OK)?;
        s.write_all(&record[..record.len() / 2])?;
        s.sync_all()?;
        std::process::exit(77)
    }
    let (p, q) = (scratch("first"), scratch("second"));
    let mut a = setup(&r, "", KEY)?;
    add(&mut a, "x")?;
    let mut first = create(&p)?;
    first.write_all(&checkpoint(&a, OK)?)?;
    first.sync_all()?;
    drop(first);
    let status = Command::new(std::env::current_exe()?)
        .args(["--exact", "interrupted_file_commit"])
        .env("AXIOM_SYNTHETIC_CHILD", std::process::id().to_string())
        .status()?;
    assert_eq!(status.code(), Some(77));
    let mut b = setup(&r, "x", KEY)?;
    let mut store = Store::open(&mut b, [File::open(&p)?, File::open(&q)?], OK, durable)?;
    assert_eq!(store.status().recovery, Recovery::DamagedSibling);
    store.allow_repair();
    assert!(matches!(store.commit(&b, OK), Err(Fault::Storage(_))));
    drop(store);
    b.undo(input(&b)?, &Budget::default())?;
    assert!(b.snapshot().is_empty());
    fs::remove_file(p)?;
    fs::remove_file(q)?;
    Ok(())
}

#[test]
fn synchronized_files_reopen_after_pruning_and_erase() -> Result<()> {
    let (a, b) = (scratch("persist-a"), scratch("persist-b"));
    let r = Registry::with_history()?;
    let mut t = setup(&r, "", KEY)?;
    let mut db = Store::open(&mut t, [create(&a)?, create(&b)?], OK, durable)?;
    let base = add(&mut t, "abc")?;
    db.commit(&t, OK)?;
    add(&mut t, "def")?;
    t.prune(base)?;
    db.commit(&t, OK)?;
    drop(db);
    let mut reopened = setup(&r, "abcdef", KEY)?;
    let open = |p| OpenOptions::new().read(true).write(true).open(p);
    let active = Store::open(&mut reopened, [open(&a)?, open(&b)?], OK, durable)?;
    assert_eq!(active.status().generation, 2);
    assert_eq!(reopened.root(), base);
    reopened.undo(input(&reopened)?, &Budget::default())?;
    assert_eq!(reopened.snapshot().chunks().collect::<String>(), "abc");
    assert!(!reopened.can_undo());
    drop(active.erase()?);
    for p in [a, b] {
        assert_eq!(p.metadata()?.len(), 0);
        fs::remove_file(p)?;
    }
    Ok(())
}
