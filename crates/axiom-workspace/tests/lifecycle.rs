//! Disposable native file, command, recovery and watcher integration.
#[path = "lifecycle/runtime.rs"]
mod scheduled;
use axiom_core::{
    Byte, TextBuffer,
    command::{Access, Arg, Budget, Call, Registry, Source},
    cursor::SelectionSet,
    history::{Input, store::Thresholds},
};
use axiom_workspace::*;
#[cfg(unix)]
use libc as _;
use proptest::{
    prelude::*,
    test_runner::{Config, RngSeed},
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
#[cfg(windows)]
use winapi_util as _;
use {chacha20poly1305 as _, fs2 as _, sha2 as _, zeroize as _};
// A child can briefly inherit open file descriptions between fork and exec,
// extending an exclusive lease past drop. Isolate immediate-reopen fixtures
// from our process launch, without retrying or relaxing the vault lock.
#[cfg(unix)]
static CHILD_LAUNCH: std::sync::RwLock<()> = std::sync::RwLock::new(());
const G: Grant = Grant {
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
const YES: Grant = Grant {
    destructive: true,
    ..G
};
const P: Privacy = Privacy {
    enabled: true,
    private: true,
    history: true,
    bytes: 8 << 20,
};
struct Dir(PathBuf);
impl Dir {
    fn new() -> Result<Self> {
        Self::under(&std::env::temp_dir())
    }
    fn under(base: &Path) -> Result<Self> {
        let mut buf = [0; 16];
        getrandom::fill(&mut buf).map_err(|_| Error::Denied)?;
        let p = fs::canonicalize(base)?.join(format!("axiom-ws-{:032x}", u128::from_le_bytes(buf)));
        fs::create_dir(&p)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&p, fs::Permissions::from_mode(0o700))?
        }
        Ok(Self(p))
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            eprintln!("fixture cleanup {:?}", e.kind())
        }
    }
}
fn reg() -> Result<Registry> {
    Registry::with_workspace().map_err(|_| Error::Config)
}
fn input(w: &Workspace<'_>, id: DocumentId) -> Result<Input> {
    Ok(Input {
        base: w.get(id)?.history().view(ViewId(1))?.stamp(),
        source: G.source,
        millis: 10,
        view: ViewId(1),
    })
}
fn add(w: &mut Workspace<'_>, id: DocumentId, text: &str) -> Result<()> {
    w.execute(
        id,
        input(w, id)?,
        Call {
            arg: Arg::Text(text),
            ..Call::new("editor.text.insert")
        },
        &Budget::default(),
    )?;
    Ok(())
}
fn text(w: &Workspace<'_>, id: DocumentId) -> Result<String> {
    Ok(w.get(id)?.history().snapshot().chunks().collect())
}

#[test]
fn byte_exact_and_external_changes() -> Result<()> {
    let d = Dir::new()?;
    let r = reg()?;
    let mut w = Workspace::new(&r, 1);
    let file = d.0.join("Қазақ語🐚");
    for data in [
        b"".as_slice(),
        b"ab\r\nc\nz\r",
        b"\xef\xbb\xbf\n\n",
        b"\xff\xfe\x34\x04\r\0\n\0",
        b"\xfe\xff\x04\x34",
    ] {
        fs::write(&file, data)?;
        let id = w.open(G, &file, None)?;
        assert_eq!(id, w.open(G, &file, None)?);
        w.save(G, id, input(&w, id)?, Target::Current)?;
        assert_eq!(fs::read(&file)?, data);
        assert_eq!(w.observe(id)?, External::Current);
        add(&mut w, id, "edit")?;
        assert!(w.get(id)?.dirty());
        w.execute(
            id,
            input(&w, id)?,
            Call::new("editor.history.undo"),
            &Budget::default(),
        )?;
        assert!(!w.get(id)?.dirty());
        w.close(G, id, input(&w, id)?)?;
    }
    let id = w.open(G, &file, None)?;
    let old = input(&w, id)?;
    add(&mut w, id, "mine")?;
    assert!(w.plan(G, id, old, Target::Current).is_err());
    let save = w.plan(G, id, input(&w, id)?, Target::Current)?;
    assert!(matches!(
        w.plan(G, id, input(&w, id)?, Target::Current),
        Err(Error::Busy)
    ));
    let ready = save.prepare();
    add(&mut w, id, "late")?;
    w.finish(G, ready, 100)?;
    assert!(w.get(id)?.dirty());
    assert_eq!(
        decode(&fs::read(&file)?, None)?
            .0
            .view()
            .chunks()
            .collect::<String>(),
        "mineд"
    );
    let prepared = w.plan(G, id, input(&w, id)?, Target::Current)?.prepare();
    fs::write(&file, "external")?;
    assert!(w.finish(G, prepared, 101).is_err());
    assert_eq!(fs::read(&file)?, b"external");
    assert_eq!(w.observe(id)?, External::Changed);
    assert!(w.reload(G, id, input(&w, id)?, None).is_err());
    assert_eq!(text(&w, id)?, "minelateд");
    let copy = d.0.join("copy");
    w.save(G, id, input(&w, id)?, Target::Copy(&copy, None))?;
    assert_eq!(w.get(id)?.path(), Some(file.as_path()));
    w.reload(YES, id, input(&w, id)?, None)?;
    assert_eq!(text(&w, id)?, "external");
    assert!(!w.get(id)?.history().can_undo());
    fs::remove_file(&file)?;
    assert_eq!(w.observe(id)?, External::Missing);
    w.save(G, id, input(&w, id)?, Target::As(&d.0.join("fresh"), None))?;
    assert!(!w.get(id)?.dirty());
    Ok(())
}
#[test]
fn grants_stale_completions_and_conversion() -> Result<()> {
    let tmp = Dir::new()?;
    let r = reg()?;
    let mut w = Workspace::new(&r, 2);
    let target = tmp.0.join("x");
    let id = w.new_document(G, 0)?;
    add(&mut w, id, "abc")?;
    let agent = Grant {
        source: Source::Agent,
        ..G
    };
    assert!(matches!(
        w.save(agent, id, input(&w, id)?, Target::As(&target, None)),
        Err(Error::Denied)
    ));
    let old = w.plan(G, id, input(&w, id)?, Target::As(&target, None))?;
    w.cancel(id)?;
    w.convert(G, id, input(&w, id)?, Encoding::Little)?;
    let job = w.plan(G, id, input(&w, id)?, Target::As(&target, None))?;
    assert_eq!(w.finish(G, old.prepare(), 9), Err(Error::Conflict));
    assert!(w.get(id)?.saving());
    assert_eq!(w.finish(agent, job.prepare(), 19), Err(Error::Denied));
    assert!(!target.exists());
    fs::write(&target, b"exists")?;
    let other = revision(&target)?;
    assert!(
        w.save(G, id, input(&w, id)?, Target::As(&target, Some(&other)))
            .is_err()
    );
    assert_eq!(fs::read(&target)?, b"exists");
    w.save(YES, id, input(&w, id)?, Target::As(&target, Some(&other)))?;
    assert_eq!(fs::read(&target)?, b"\xff\xfea\0b\0c\0");
    w.convert(G, id, input(&w, id)?, Encoding::Utf8)?;
    assert!(w.get(id)?.due(AutoSave::Idle(20), 30, false));
    assert!(!w.get(id)?.due(AutoSave::Idle(20), 29, false));
    let alias = tmp.0.join("link");
    fs::hard_link(&target, &alias)?;
    assert_eq!(w.open(G, &alias, None)?, id);
    assert!(w.save(G, id, input(&w, id)?, Target::Current).is_err());
    w.trust(Trust::Restricted);
    w.trust(Trust::Trusted);
    assert_eq!(w.open(G, &alias, None), Err(Error::Denied));
    Ok(())
}

#[test]
fn roots_rules_events_and_effects() -> Result<()> {
    let tmp = Dir::new()?;
    let path = &tmp.0;
    let other = Dir::new()?;
    let r = reg()?;
    let mut w = Workspace::new(&r, 4);
    assert!(Manifest::parse("AXIOM1\ntrust=true").is_err());
    w.configure(
        G,
        Manifest::parse("AXIOM1\n0\tbuild\n1\t*.bin")?,
        &[path.clone(), other.0.clone()],
    )?;
    let k = w.roots().iter().next().ok_or(Error::Missing)?.0;
    assert!(w.add_root(G, path, Rules::default()).is_err());
    assert!(w.roots().resolve(k, Path::new("../escape")).is_err());
    assert_eq!(
        w.act(G, k, Path::new("build"), Action::Directory),
        Err(Error::Denied)
    );
    w.trust(Trust::Trusted);
    let mut watcher = Watcher::default();
    watcher.poll(w.roots(), Route(k, PathBuf::new()), 0)?;
    w.act(G, k, Path::new("build"), Action::Directory)?;
    fs::write(path.join(".gitignore"), "*.tmp\n!a.tmp\n")?;
    for name in ["a.tmp", "b.tmp", "one"] {
        fs::write(path.join(name), "test")?
    }
    let mut walk = w.roots().walk(k, true, true, 100)?;
    let mut listed = vec![];
    while let Some(e) = walk.step(|| false)? {
        listed.push(e.path)
    }
    assert!(
        listed.contains(&"a.tmp".into())
            && !listed.contains(&"b.tmp".into())
            && !listed.contains(&"build".into())
    );
    assert!(matches!(
        w.roots().walk(k, true, false, 0)?.step(|| false),
        Err(Error::Limit)
    ));
    assert!(matches!(
        w.roots().walk(k, true, false, 20)?.step(|| true),
        Err(Error::Cancelled)
    ));
    watcher.poll(w.roots(), Route(k, PathBuf::new()), 5)?;
    watcher.hint(Route(k, "one".into()), 6);
    assert!(matches!(watcher.drain(54),Events::Changed(e) if e.is_empty()));
    assert!(matches!(watcher.drain(55),Events::Changed(e) if e.len()==5));
    for i in 0..4100 {
        watcher.hint(Route(k, i.to_string().into()), 60)
    }
    assert!(matches!(watcher.drain(110), Events::Rescan));
    w.act(G, k, Path::new("one"), Action::Copy(Path::new("two")))?;
    w.act(YES, k, Path::new("two"), Action::Move(Path::new("three")))?;
    assert!(w.act(G, k, Path::new("three"), Action::Delete).is_err());
    w.act(YES, k, Path::new("three"), Action::Delete)?;
    let id = w.open(G, &path.join("one"), None)?;
    add(&mut w, id, "mine")?;
    w.remove_root(G, k)?;
    assert!(w.get(id)?.dirty());
    Ok(())
}

#[test]
fn encrypted_reopen_wrong_key_missing_backing_and_slots() -> Result<()> {
    #[cfg(unix)]
    let _no_launch = CHILD_LAUNCH.read().map_err(|_| Error::Config)?;
    let tmp = Dir::new()?;
    let project = Dir::new()?;
    let file = project.0.join("a");
    fs::write(&file, "saved")?;
    let r = reg()?;
    let mut w = Workspace::new(&r, 7);
    w.add_root(G, &project.0, Rules::default())?;
    w.trust(Trust::Trusted);
    let id = w.open(G, &file, None)?;
    w.attach(
        id,
        ViewId(2),
        SelectionSet::new(w.get(id)?.history().snapshot(), Byte(1))?,
        G,
    )?;
    let other = w.new_document(G, 0)?;
    add(&mut w, id, "confidential")?;
    add(&mut w, other, "untitled")?;
    assert!(Vault::open(&tmp.0, 7, [3; 32], Privacy::default()).is_err());
    let mut v = Vault::open(&tmp.0, 7, [3; 32], P)?;
    assert!(matches!(
        Vault::open(&tmp.0, 7, [3; 32], P),
        Err(Error::Busy)
    ));
    assert!(
        v.tick(&mut w, P, 4999, 23, Thresholds::default(), false)?
            .is_none()
    );
    assert_eq!(
        v.tick(&mut w, P, 5000, 24, Thresholds::default(), false)?
            .ok_or(Error::Missing)?
            .documents,
        2
    );
    assert!(w.get(id)?.protected_version().is_some());
    add(&mut w, other, "2")?;
    v.checkpoint(&mut w, P, 25, true)?;
    assert!(v.bytes()? > 0);
    drop(v);
    assert!(matches!(
        Vault::open(&tmp.0, 7, [9; 32], P),
        Err(Error::Corrupt)
    ));
    let mut v = Vault::open(&tmp.0, 7, [3; 32], P)?;
    let (mut restored, issues) = v.recover(&r, P, |_| true)?;
    assert!(issues.is_empty());
    assert_eq!(restored.roots().trust(), Trust::Unknown);
    assert_eq!(restored.active(), Some(other));
    assert_eq!(text(&restored, other)?, "untitled2");
    assert!(restored.get(id)?.history().view(ViewId(2)).is_ok());
    assert!(add(&mut restored, id, "denied").is_err());
    restored.policy(id, ViewId(1), G.access)?;
    restored.execute(
        id,
        input(&restored, id)?,
        Call::new("editor.history.undo"),
        &Budget::default(),
    )?;
    assert!(!restored.get(id)?.dirty());
    drop(v);
    let slot = tmp.0.join(format!("{:032x}-1.axd", 7));
    assert!(!fs::read(&slot)?.windows(12).any(|s| s == b"confidential"));
    fs::write(&slot, b"torn")?;
    fs::remove_file(&file)?;
    let mut v = Vault::open(&tmp.0, 7, [3; 32], P)?;
    assert!(v.blocked());
    let (mut restored, issues) = v.recover(&r, P, |_| true)?;
    assert!(issues.contains(&Issue::Backing(id, External::Missing)));
    assert_eq!(text(&restored, id)?, "confidentialsaved");
    assert_eq!(text(&restored, other)?, "untitled");
    assert_eq!(
        v.checkpoint(&mut restored, P, 26, false),
        Err(Error::Damaged)
    );
    assert!(!file.exists());
    Ok(())
}

#[test]
fn interrupted_before_replace() -> Result<()> {
    if let Some(temp) = std::env::var_os("AXIOM_SYNTHETIC_CHILD_DIR") {
        let tmp = PathBuf::from(temp);
        let wreg = reg()?;
        let mut w = Workspace::new(&wreg, 1);
        let id = w.new_document(G, 0)?;
        add(&mut w, id, "draft")?;
        let mut v = Vault::open(&tmp, 1, [1; 32], P)?;
        let save = w.plan(G, id, input(&w, id)?, Target::As(&tmp.join("new"), None))?;
        v.checkpoint(&mut w, P, 1, false)?;
        let _ready = save.prepare();
        std::process::exit(73)
    }
    let tmp = Dir::new()?;
    #[cfg(unix)]
    let launch = CHILD_LAUNCH.write().map_err(|_| Error::Config)?;
    let mut child = Command::new(std::env::current_exe()?)
        .args(["--exact", "interrupted_before_replace"])
        .env("AXIOM_SYNTHETIC_CHILD_DIR", &tmp.0)
        .spawn()?;
    #[cfg(unix)]
    drop(launch);
    let status = child.wait()?;
    assert_eq!(status.code(), Some(73));
    assert!(!tmp.0.join("new").exists());
    let mut v = Vault::open(&tmp.0, 1, [1; 32], P)?;
    let r = reg()?;
    let (w, issues) = v.recover(&r, P, |p| p.starts_with(&tmp.0))?;
    assert!(matches!(issues.as_slice(), [Issue::Staged(_)]));
    assert_eq!(text(&w, w.active().ok_or(Error::Missing)?)?, "draft");
    Ok(())
}
#[cfg(unix)]
#[test]
fn unix_permissions_links_names_and_devices() -> Result<()> {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let tmp = Dir::new()?;
    #[cfg(not(target_os = "macos"))]
    let p = {
        use std::os::unix::ffi::OsStrExt;
        tmp.0.join(std::ffi::OsStr::from_bytes(b"\xff.sh"))
    };
    // APFS can reject a non-UTF-8 name before the adapter is invoked.
    #[cfg(target_os = "macos")]
    let p = tmp.0.join("e\u{301}.sh");
    fs::write(&p, b"x")?;
    fs::set_permissions(&p, fs::Permissions::from_mode(0o750))?;
    let link = tmp.0.join("link");
    symlink(&p, &link)?;
    assert!(revision(&link).is_err());
    // Keep sockaddr_un.sun_path within its native limit even on long runner temp paths.
    let short = Dir::under(Path::new("/tmp"))?;
    let socket = short.0.join("sock");
    let _listener = std::os::unix::net::UnixListener::bind(&socket)?;
    assert!(matches!(revision(&socket), Err(Error::Kind)));
    let r = reg()?;
    let mut w = Workspace::new(&r, 4);
    let id = w.open(G, &p, None)?;
    w.save(G, id, input(&w, id)?, Target::Current)?;
    assert_eq!(p.metadata()?.permissions().mode() & 0o777, 0o750);
    Ok(())
}
#[cfg(windows)]
#[test]
fn windows_names_and_sharing() -> Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    let tmp = Dir::new()?;
    let p = tmp.0.join("abc");
    fs::write(&p, b"old")?;
    for n in ["COM1", "NUL.txt", "a:b", "trailing."] {
        assert_eq!(revision(&tmp.0.join(n)), Err(Error::Path))
    }
    let r = reg()?;
    let mut w = Workspace::new(&r, 5);
    let id = w.open(G, &p, None)?;
    assert_eq!(id, w.open(G, &tmp.0.join("ABC"), None)?);
    let job = w.plan(G, id, input(&w, id)?, Target::Current)?.prepare();
    let locked = fs::File::options().read(true).share_mode(0).open(&p)?;
    assert!(w.finish(G, job, 5).is_err());
    drop(locked);
    assert_eq!(fs::read(p)?, b"old");
    Ok(())
}
#[test]
fn binary_and_malformed_input() {
    for data in [
        b"\0".as_slice(),
        b"\xff",
        b"\xff\xfe\x34",
        b"\x89PNG",
        b"\xfe\xff\xd8\x00",
    ] {
        assert!(decode(data, None).is_err())
    }
}

#[test]
fn denied_restore_paths_and_replaced_slots() -> Result<()> {
    let private = Dir::new()?;
    let project = Dir::new()?;
    let file = project.0.join("doc");
    fs::write(&file, b"on disk")?;
    let r = reg()?;
    let mut w = Workspace::new(&r, 21);
    let id = w.open(G, &file, None)?;
    let hidden = w.new_document(G, 0)?;
    w.exclude(hidden, true)?;
    let mut v = Vault::open(&private.0, 21, [7; 32], P)?;
    assert_eq!(v.checkpoint(&mut w, P, 1, false)?.documents, 1);
    let (mut x, _) = v.recover(&r, P, |_| false)?;
    assert_eq!(x.observe(id), Err(Error::Denied));
    assert_eq!(x.order(), &[id]);
    let (outside, _, _) = x.compare(G, id, None)?;
    assert!(outside.same_text(w.get(id)?.history().snapshot()));
    let slot = private.0.join(format!("{:032x}-1.axd", 21));
    fs::rename(&slot, private.0.join("orphan"))?;
    fs::write(&slot, b"third party")?;
    assert_eq!(v.checkpoint(&mut w, P, 2, false), Err(Error::Conflict));
    assert_eq!(fs::read(slot)?, b"third party");
    Ok(())
}
#[test]
fn save_boundary_and_revoked_permit() -> Result<()> {
    let temp = Dir::new()?;
    let p = temp.0.join("draft");
    let r = reg()?;
    let mut w = Workspace::new(&r, 4);
    let id = w.new_document(G, 0)?;
    add(&mut w, id, "a")?;
    let plan = w.plan(G, id, input(&w, id)?, Target::As(&p, None))?;
    add(&mut w, id, "b")?;
    w.finish(G, plan.prepare(), 11)?;
    w.execute(
        id,
        input(&w, id)?,
        Call::new("editor.history.undo"),
        &Budget::default(),
    )?;
    assert!(!w.get(id)?.dirty());
    add(&mut w, id, "b")?;
    let plan = w.plan(G, id, input(&w, id)?, Target::Current)?.prepare();
    w.policy(id, ViewId(1), Access::default())?;
    w.policy(id, ViewId(1), G.access)?;
    assert_eq!(w.finish(G, plan, 12), Err(Error::Conflict));
    assert_eq!(fs::read(&p)?, b"a");
    Ok(())
}
proptest! {
#![proptest_config(Config{cases:128,rng_seed:RngSeed::Fixed(9009),..Config::default()})]
#[test]
fn codecs_round_trip(s in "[A-Za-zЖ漢é😀\\r\\n]{0,128}"){
let b=TextBuffer::from_text(&s)?;
for e in [Encoding::Utf8,Encoding::Bom,Encoding::Big,Encoding::Little,Encoding::RawBig,Encoding::RawLittle]{
let mut v=vec![];encode(b.view(),e,&mut v)?;
let (other,found)=decode(&v,Some(e))?;
prop_assert_eq!(e,found);
prop_assert!(b.view().same_text(other.view()))
}
}
#[test]
fn rejected_actions_preserve_file(name in "[a-z]{1,8}", content in "[a-z😀]{0,40}"){
let tmp=Dir::new()?;let p=tmp.0.join(format!("data-{name}"));
fs::write(&p,&content)?;
let r=reg()?;let mut w=Workspace::new(&r,7);let id=w.new_document(G,0)?;
let i=input(&w,id)?;
prop_assert!(w.save(G,id,i,Target::As(&p,None)).is_err());
prop_assert_eq!(fs::read_to_string(&p)?,content);
prop_assert!(w.get(id)?.dirty());
}
}
