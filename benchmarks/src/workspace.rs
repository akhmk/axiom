//! Bounded, warm synthetic workspace and encrypted persistence measurements.
use crate::{buffer::Case, platform};
use axiom_core::{
    command::{Access, Arg, Budget, Call, Registry, Source},
    history::Input,
};
use axiom_workspace::{
    Grant, Privacy, Route, Rules, Target, Vault, ViewId, Watcher, Workspace, decode, encode,
    revision,
};
use std::{
    fs,
    io::{Error, Result},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
pub(crate) const G: Grant = Grant {
    source: Source::Keyboard,
    access: Access {
        read: true,
        write: true,
        interact: true,
        disabled: false,
        read_only: false,
    },
    destructive: false,
    basic_metadata: true,
};
const P: Privacy = Privacy {
    enabled: true,
    private: true,
    history: false,
    bytes: 512 << 20,
};
fn ok(value: bool) -> Result<()> {
    if value {
        Ok(())
    } else {
        Err(Error::other("workspace assertion"))
    }
}
pub(crate) struct Temp(pub(crate) PathBuf);
impl Temp {
    pub(crate) fn new() -> Result<Self> {
        let path = fs::canonicalize(std::env::temp_dir())?.join(format!(
            "axiom-synthetic-{}-{}",
            std::process::id(),
            std::time::UNIX_EPOCH
                .elapsed()
                .map_err(Error::other)?
                .as_nanos()
        ));
        fs::create_dir(&path)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?
        }
        Ok(Self(path))
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("fixture cleanup failed {:?}", e.kind())
        }
    }
}
fn files(reg: &Registry, size: usize, end: Instant, smoke: bool) -> Result<()> {
    let tmp = Temp::new()?;
    let vdir = Temp::new()?;
    let p = tmp.0.join("fixture");
    let b = b"let x = 2;\r\n"
        .iter()
        .copied()
        .cycle()
        .take(size)
        .collect::<Vec<_>>();
    fs::write(&p, &b)?;
    let c = Case {
        kind: "warm_bytes",
        size,
        end,
    };
    let n = if smoke || size >= 100 << 20 {
        2
    } else if size >= 1 << 20 {
        5
    } else {
        100
    };
    c.measure("load", n, size, |_| {
        let mut w = Workspace::new(reg, 1);
        let t = Instant::now();
        let id = w.open(G, &p, None).map_err(Error::other)?;
        let dt = t.elapsed();
        ok(w.get(id)
            .map_err(Error::other)?
            .history()
            .snapshot()
            .len_bytes()
            == size)?;
        Ok((dt, w))
    })?;
    c.measure("decode", n, size, |_| {
        let t = Instant::now();
        let doc = decode(&b, None).map_err(Error::other)?;
        Ok((t.elapsed(), doc))
    })?;
    let mut w = Workspace::new(reg, 1);
    let id = w.open(G, &p, None).map_err(Error::other)?;
    let d = w.get(id).map_err(Error::other)?;
    c.measure("encode", n, size, |_| {
        let mut out = Vec::with_capacity(size);
        let t = Instant::now();
        encode(d.history().snapshot(), d.encoding(), &mut out).map_err(Error::other)?;
        let dt = t.elapsed();
        ok(out == b)?;
        Ok((dt, ()))
    })?;
    c.measure("revision", n, size, |_| {
        let t = Instant::now();
        let r = revision(&p).map_err(Error::other)?;
        Ok((t.elapsed(), r))
    })?;
    let input = |w: &Workspace<'_>| -> Result<Input> {
        Ok(Input {
            view: ViewId(1),
            base: w
                .get(id)
                .map_err(Error::other)?
                .history()
                .view(ViewId(1))
                .map_err(Error::other)?
                .stamp(),
            source: G.source,
            millis: 1,
        })
    };
    let mut phases = Vec::with_capacity(n);
    c.measure("save", n, size, |sample| {
        let i = input(&w)?;
        let t = Instant::now();
        let job = w.plan(G, id, i, Target::Current).map_err(Error::other)?;
        let checked = Instant::now();
        let ready = job.prepare();
        let written = Instant::now();
        let result = w.finish(G, ready, i.millis).map_err(Error::other)?;
        let done = Instant::now();
        if sample > 0 {
            phases.push([
                (checked - t).as_nanos(),
                (written - checked).as_nanos(),
                (done - written).as_nanos(),
            ]);
        }
        Ok((done - t, result))
    })?;
    println!("save_phases_ns\t{size}\t{phases:?}");
    ok(fs::read(&p)? == b)?;
    w.execute(
        id,
        input(&w)?,
        Call {
            arg: Arg::Text("λ"),
            ..Call::new("editor.text.insert")
        },
        &Budget::default(),
    )
    .map_err(Error::other)?;
    let fid = revision(&p).map_err(Error::other)?.id;
    c.measure("lookup", 1000, 1, |_| {
        let t = Instant::now();
        let found = w.find(std::hint::black_box(Path::new("absent")), Some(fid));
        let dt = t.elapsed();
        ok(found == Some(id))?;
        Ok((dt, found))
    })?;
    c.measure("dirty", 1000, 1, |_| {
        let t = Instant::now();
        let dirty = w.get(id).map_err(Error::other)?.dirty();
        let dt = t.elapsed();
        ok(dirty)?;
        Ok((dt, dirty))
    })?;
    let mut vault = Vault::open(&vdir.0, 1, [4; 32], P).map_err(Error::other)?;
    c.measure("session_checkpoint", n, size, |_| {
        let t = Instant::now();
        let info = vault
            .checkpoint(&mut w, P, 123, false)
            .map_err(Error::other)?;
        Ok((t.elapsed(), info))
    })?;
    c.measure("session_recover", n, size, |_| {
        let t = Instant::now();
        let (reopened, issues) = vault
            .recover(reg, P, |path| path == p)
            .map_err(Error::other)?;
        let dt = t.elapsed();
        ok(issues.is_empty()
            && reopened
                .get(id)
                .map_err(Error::other)?
                .history()
                .snapshot()
                .same_text(w.get(id).map_err(Error::other)?.history().snapshot()))?;
        Ok((dt, reopened))
    })?;
    let m = platform::snapshot(std::process::id(), Instant::now() + Duration::from_secs(15))?;
    println!(
        "storage\t{size}\t{}\t{m:?}",
        vault.bytes().map_err(Error::other)?
    );
    Ok(())
}
fn tree(reg: &Registry, size: usize, end: Instant) -> Result<()> {
    let temp = Temp::new()?;
    for i in 0..size {
        let parent = temp.0.join((i / 1000).to_string());
        if i % 1000 == 0 {
            if Instant::now() > end {
                return Err(Error::other("fixture deadline"));
            }
            fs::create_dir(&parent)?
        }
        fs::File::create_new(parent.join(i.to_string()))?;
    }
    let c = Case {
        kind: "entries",
        size,
        end,
    };
    let rules = Rules::parse("*.tmp\nbuild\n!keep.tmp").map_err(Error::other)?;
    c.measure("initialize", 100, 1, |_| {
        let t = Instant::now();
        let mut w = Workspace::new(reg, 1);
        w.add_root(G, &temp.0, rules.clone())
            .map_err(Error::other)?;
        Ok((t.elapsed(), w))
    })?;
    let mut w = Workspace::new(reg, 1);
    let k = w
        .add_root(G, &temp.0, rules.clone())
        .map_err(Error::other)?;
    c.measure("enumerate", 3, size, |_| {
        let t = Instant::now();
        let mut walk = w
            .roots()
            .walk(k, true, true, size + 1024)
            .map_err(Error::other)?;
        let mut count = 0;
        while let Some(e) = walk.step(|| false).map_err(Error::other)? {
            count += usize::from(!e.directory)
        }
        let dt = t.elapsed();
        ok(count == size)?;
        Ok((dt, count))
    })?;
    let mut watch = Watcher::default();
    c.measure("ignore", 1000, 1, |_| {
        let t = Instant::now();
        let value = rules.matches(std::hint::black_box("test.tmp"));
        Ok((t.elapsed(), value))
    })?;
    c.measure("watch_burst", 100, 1000, |_| {
        let t = Instant::now();
        for i in 0..1000 {
            watch.hint(Route(k, (i % 50).to_string().into()), 0)
        }
        let events = watch.drain(50);
        Ok((t.elapsed(), events))
    })?;
    let m = platform::snapshot(std::process::id(), Instant::now() + Duration::from_secs(15))?;
    println!("tree_memory\t{size}\t{m:?}");
    Ok(())
}
pub(crate) fn run(mode: &str) -> Result<()> {
    let end = Instant::now() + Duration::from_secs(900);
    let reg = Registry::with_workspace().map_err(Error::other)?;
    println!(
        "AXIOM-WORKSPACE\t1\t{mode}\t{}\t{}\t{}\t{}\t{}",
        env!("BUILD_TARGET"),
        env!("BUILD_RUSTC"),
        env!("PROFILE_NAME"),
        env!("BUILD_REV"),
        env!("TREE")
    );
    println!("environment\t{:?}", platform::metadata());
    let sizes: &[usize] = match mode {
        "stress" => &[100 << 20],
        "smoke" => &[1024],
        "trees" => &[],
        _ => &[1024, 10240, 102400, 1 << 20, 10 << 20],
    };
    for &size in sizes {
        files(&reg, size, end, mode == "smoke")?
    }
    let counts: &[usize] = match mode {
        "trees" => &[100_000],
        "smoke" => &[10],
        "stress" => &[],
        _ => &[1000, 10000],
    };
    for &size in counts {
        tree(&reg, size, end)?
    }
    println!("status\tpassed");
    Ok(())
}
