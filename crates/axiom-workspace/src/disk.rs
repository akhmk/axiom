use super::*;
use axiom_core::MAX_BYTES;
use fs2::FileExt;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, Metadata, OpenOptions},
    io::{BufWriter, Read, Write},
    path::Component,
    time::SystemTime,
};

const RAW: u64 = (MAX_BYTES * 2 + 3) as u64;
/// Exact format of external bytes. BOM-less UTF-16 requires explicit selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Encoding {
    /// Strict UTF-8.
    Utf8,
    /// UTF-8 signature.
    Bom,
    /// Signed UTF-16 LE.
    Little,
    /// Signed UTF-16 BE.
    Big,
    /// Unsigned UTF-16 LE.
    RawLittle,
    /// Unsigned UTF-16 BE.
    RawBig,
}
impl Encoding {
    pub(crate) fn parse(tag: u8) -> Result<Self> {
        [
            Self::Utf8,
            Self::Bom,
            Self::Little,
            Self::Big,
            Self::RawLittle,
            Self::RawBig,
        ]
        .get(tag as usize)
        .copied()
        .ok_or(Error::Encoding)
    }
    fn bom(self) -> &'static [u8] {
        match self {
            Self::Bom => b"\xef\xbb\xbf",
            Self::Little => b"\xff\xfe",
            Self::Big => b"\xfe\xff",
            _ => b"",
        }
    }
    fn little(self) -> bool {
        matches!(self, Self::Little | Self::RawLittle)
    }
}
/// Decode strictly. Reject unsupported signatures and ambiguous binary data.
pub fn decode(raw: &[u8], specified: Option<Encoding>) -> Result<(TextBuffer, Encoding)> {
    use Encoding::*;
    if raw.len() as u64 > RAW {
        return Err(Error::Limit);
    }
    if [
        b"\x89PNG".as_slice(),
        b"PK\x03\x04",
        b"\x7fELF",
        b"%PDF-",
        b"\xff\xd8\xff",
    ]
    .iter()
    .any(|sig| raw.starts_with(sig))
    {
        return Err(Error::Binary);
    }
    let enc = specified.unwrap_or_else(|| {
        [Bom, Little, Big]
            .into_iter()
            .find(|e| raw.starts_with(e.bom()))
            .unwrap_or(Utf8)
    });
    let bytes = raw.strip_prefix(enc.bom()).ok_or(Error::Encoding)?;
    let owned;
    let s = if matches!(enc, Utf8 | Bom) {
        if bytes.contains(&0) {
            return Err(Error::Binary);
        }
        std::str::from_utf8(bytes).map_err(|_| Error::Encoding)?
    } else {
        if bytes.len() % 2 != 0 {
            return Err(Error::Encoding);
        }
        let mut out = String::with_capacity(bytes.len() / 2);
        for c in char::decode_utf16(bytes.chunks_exact(2).map(|b| {
            if enc.little() {
                u16::from_le_bytes([b[0], b[1]])
            } else {
                u16::from_be_bytes([b[0], b[1]])
            }
        })) {
            out.push(c.map_err(|_| Error::Encoding)?);
            if out.len() > MAX_BYTES {
                return Err(Error::Limit);
            }
        }
        owned = out;
        &owned
    };
    if s.contains('\0')
        || s.bytes().filter(|b| matches!(*b,1..=8|11|14..=31)).count() * 10 > s.len()
    {
        return Err(Error::Binary);
    }
    Ok((TextBuffer::from_text(s)?, enc))
}
/// Stream exact logical contents, preserving endings. Caller owns flush and sync.
pub fn encode(s: &Snapshot, enc: Encoding, mut w: impl Write) -> Result<()> {
    let mut controls = 0;
    w.write_all(enc.bom())?;
    for piece in s.chunks() {
        if piece.contains('\0') {
            return Err(Error::Binary);
        }
        controls += piece
            .bytes()
            .filter(|b| matches!(*b,1..=8|11|14..=31))
            .count();
        if matches!(enc, Encoding::Utf8 | Encoding::Bom) {
            w.write_all(piece.as_bytes())?
        } else {
            for x in piece.encode_utf16() {
                w.write_all(&if enc.little() {
                    x.to_le_bytes()
                } else {
                    x.to_be_bytes()
                })?
            }
        }
    }
    if controls * 10 > s.len_bytes() {
        return Err(Error::Binary);
    }
    Ok(())
}
/// Volume and object numbers, only meaningful for the observed lifetime.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FileId(pub(crate) u64, pub(crate) u64);
/// Full external precondition, including exact content and metadata.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Revision {
    /// Native identity.
    pub id: FileId,
    /// Digest of encoded bytes, including any signature.
    pub digest: [u8; 32],
    /// Logical size.
    pub size: u64,
    /// Observed modification time.
    pub modified: SystemTime,
    /// Permission hint. Actual access can still fail.
    pub readonly: bool,
    pub(crate) links: u64,
    pub(crate) mode: u32,
}
#[cfg(unix)]
fn info(f: &File) -> Result<(FileId, u64, u32)> {
    use std::os::unix::fs::MetadataExt;
    let m = f.metadata()?;
    Ok((FileId(m.dev(), m.ino()), m.nlink(), m.mode()))
}
#[cfg(windows)]
fn info(f: &File) -> Result<(FileId, u64, u32)> {
    let m = winapi_util::file::information(f)?;
    Ok((
        FileId(m.volume_serial_number(), m.file_index()),
        m.number_of_links(),
        m.file_attributes() as u32,
    ))
}
pub(crate) fn link(m: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        m.file_attributes() & 0x400 != 0
    }
    #[cfg(unix)]
    {
        m.is_symlink()
    }
}
pub(crate) fn legal(p: &Path) -> Result<()> {
    if p.as_os_str().is_empty() || p.as_os_str().as_encoded_bytes().len() > 65536 {
        return Err(Error::Path);
    }
    for c in p.components() {
        match c {
            Component::ParentDir => return Err(Error::Path),
            #[cfg(windows)]
            Component::Prefix(x)
                if !matches!(
                    x.kind(),
                    std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)
                ) =>
            {
                return Err(Error::Path);
            }
            #[cfg(windows)]
            Component::Normal(n) => {
                let s = n.to_string_lossy();
                let first = s
                    .split('.')
                    .next()
                    .unwrap_or("")
                    .trim_end()
                    .to_ascii_uppercase();
                if s.ends_with([' ', '.'])
                    || s.contains([':', '*', '?', '"', '<', '>', '|', '/'])
                    || matches!(
                        first.as_str(),
                        "CON" | "NUL" | "PRN" | "AUX" | "CONIN$" | "CONOUT$"
                    )
                    || ["COM", "LPT"].iter().any(|x| {
                        first.strip_prefix(x).is_some_and(|tail| {
                            tail.chars().count() == 1 && "0123456789¹²³".contains(tail)
                        })
                    })
                {
                    return Err(Error::Path);
                }
            }
            _ => {}
        }
    }
    Ok(())
}
pub(crate) fn check(p: &Path) -> Result<()> {
    if !p.is_absolute() {
        return Err(Error::Path);
    }
    legal(p)?;
    let mut cur = PathBuf::new();
    for c in p.components() {
        cur.push(c);
        if matches!(c, Component::Normal(_)) && link(&fs::symlink_metadata(&cur)?) {
            return Err(Error::Kind);
        }
    }
    Ok(())
}
pub(crate) fn dir(p: &Path) -> Result<FileId> {
    check(p)?;
    if !p.is_dir() {
        return Err(Error::Kind);
    }
    let mut opt = File::options();
    opt.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opt.custom_flags(0x02000000 | 0x00200000);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opt.custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY);
    }
    let f = opt.open(p)?;
    if link(&f.metadata()?) {
        return Err(Error::Kind);
    }
    Ok(info(&f)?.0)
}
pub(crate) fn parent(p: &Path) -> Result<(&Path, FileId)> {
    legal(p)?;
    let d = p.parent().ok_or(Error::Path)?;
    if p.file_name().is_none() {
        return Err(Error::Path);
    }
    Ok((d, dir(d)?))
}
pub(crate) fn options() -> OpenOptions {
    let mut o = File::options();
    o.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        o.custom_flags(0x00200000);
    }
    o
}
pub(crate) fn open(p: &Path) -> Result<File> {
    check(p)?;
    if !fs::symlink_metadata(p)?.is_file() {
        return Err(Error::Kind);
    }
    let f = options().open(p)?;
    regular(&f)?;
    Ok(f)
}
pub(crate) fn regular(f: &File) -> Result<FileId> {
    let m = f.metadata()?;
    if !m.is_file() || link(&m) {
        return Err(Error::Kind);
    }
    Ok(info(f)?.0)
}
pub(crate) fn single(f: &File) -> Result<()> {
    regular(f)?;
    if info(f)?.1 != 1 {
        return Err(Error::Alias);
    }
    Ok(())
}
fn read(f: &File, collect: Option<&mut Vec<u8>>) -> Result<Revision> {
    read_limit(f, collect, RAW, |_, _| Ok(()))
}
fn read_limit(
    f: &File,
    mut collect: Option<&mut Vec<u8>>,
    limit: u64,
    mut progress: impl FnMut(u64, u64) -> Result<()>,
) -> Result<Revision> {
    let limit = limit.min(RAW);
    let m = f.metadata()?;
    let (id, links, mode) = info(f)?;
    if m.len() > limit {
        return Err(Error::Limit);
    }
    progress(0, m.len())?;
    if let Some(out) = collect.as_mut() {
        out.try_reserve_exact(usize::try_from(m.len()).map_err(|_| Error::Limit)?)
            .map_err(|_| Error::Limit)?;
    }
    let mut reader = f.take(limit + 1);
    let mut hash = Sha256::new();
    let mut buf = [0; 32768];
    let mut size = 0;
    loop {
        let n = match reader.read(&mut buf) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            r => r?,
        };
        if n == 0 {
            break;
        }
        size += n as u64;
        if size > limit {
            return Err(Error::Limit);
        }
        if size > m.len() {
            return Err(Error::Conflict);
        }
        hash.update(&buf[..n]);
        if let Some(out) = collect.as_mut() {
            out.extend_from_slice(&buf[..n]);
        }
        progress(size, m.len())?;
    }
    let modified = m.modified()?;
    if size != m.len() || modified != f.metadata()?.modified()? || info(f)? != (id, links, mode) {
        return Err(Error::Conflict);
    }
    Ok(Revision {
        id,
        digest: hash.finalize().into(),
        size,
        modified,
        readonly: m.permissions().readonly(),
        links,
        mode,
    })
}
/// Revalidate a user-selected regular file including content.
pub fn revision(p: &Path) -> Result<Revision> {
    revision_with(p, |_, _| Ok(()))
}
fn revision_with(p: &Path, progress: impl FnMut(u64, u64) -> Result<()>) -> Result<Revision> {
    let f = open(p)?;
    let r = read_limit(&f, None, RAW, progress)?;
    if regular(&open(p)?)? != r.id {
        return Err(Error::Conflict);
    }
    Ok(r)
}
pub(crate) fn load(p: &Path, enc: Option<Encoding>) -> Result<(TextBuffer, Encoding, Revision)> {
    load_limit(p, enc, RAW, |_, _| Ok(()))
}
pub(crate) fn load_limit(
    p: &Path,
    enc: Option<Encoding>,
    limit: u64,
    mut progress: impl FnMut(u64, u64) -> Result<()>,
) -> Result<(TextBuffer, Encoding, Revision)> {
    let mut v = Vec::new();
    // Both passes are bounded by RAW. Report actual I/O, never estimated decode time.
    let r = read_limit(&open(p)?, Some(&mut v), limit, |n, len| {
        progress(n, 2 * len)
    })?;
    let (b, e) = decode(&v, enc)?;
    drop(v);
    let checked = revision_with(p, |n, len| {
        if len != r.size {
            return Err(Error::Conflict);
        }
        progress(r.size + n, 2 * r.size)
    })?;
    if checked != r {
        return Err(Error::Conflict);
    }
    Ok((b, e, r))
}
pub(crate) fn sync_dir(path: &Path) -> Result<()> {
    #[cfg(unix)]
    File::open(path)?.sync_all()?;
    #[cfg(windows)]
    let _ = path;
    Ok(())
}
pub(crate) fn exclusive(f: &File) -> Result<()> {
    FileExt::try_lock_exclusive(f).map_err(|_| Error::Busy)
}
pub(crate) fn candidate(p: &Path, expected: Option<&Revision>) -> Result<()> {
    match (expected, revision(p)) {
        (None, Err(Error::Io(io::ErrorKind::NotFound, _))) => Ok(()),
        (None, Ok(_)) => Err(Error::Exists),
        (Some(r), Ok(x)) if r == &x => {
            if x.links != 1 {
                return Err(Error::Alias);
            }
            if x.readonly {
                return Err(Error::Metadata);
            }
            #[cfg(unix)]
            if x.mode & 0o7000 != 0 {
                return Err(Error::Metadata);
            }
            #[cfg(windows)]
            if x.mode & !(0x20 | 0x80) != 0 {
                return Err(Error::Metadata);
            }
            Ok(())
        }
        (_, Err(e)) => Err(e),
        _ => Err(Error::Conflict),
    }
}
pub(crate) struct Stage {
    path: PathBuf,
    parent: FileId,
    dest: PathBuf,
    id: FileId,
    digest: [u8; 32],
}
struct VerifiedWriter<'a>(&'a File, Sha256);
impl Write for VerifiedWriter<'_> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let n = self.0.write(b)?;
        self.1.update(&b[..n]);
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}
pub(crate) fn sibling(p: &Path, token: u128) -> PathBuf {
    p.with_file_name(format!(".axiom-{token:032x}.stage"))
}
impl Stage {
    pub(crate) fn matches(&self, r: &Revision) -> bool {
        self.digest == r.digest
    }
    pub(crate) fn write(
        p: &Path,
        parent_id: FileId,
        token: u128,
        write: impl FnOnce(&mut dyn Write) -> Result<()>,
    ) -> Result<Self> {
        let (d, id) = parent(p)?;
        if id != parent_id {
            return Err(Error::Conflict);
        }
        let path = sibling(p, token);
        let f = options().write(true).create_new(true).open(&path)?;
        let mut sink = VerifiedWriter(&f, Sha256::new());
        let mut writer = BufWriter::with_capacity(65536, &mut sink);
        write(&mut writer)?;
        writer
            .flush()
            .and_then(|()| f.sync_all())
            .map_err(|e| Error::Staged(e.kind(), e.raw_os_error()))?;
        drop(writer);
        single(&f)?;
        sync_dir(d)?;
        Ok(Self {
            path,
            parent: id,
            dest: p.to_owned(),
            id: regular(&f)?,
            digest: sink.1.finalize().into(),
        })
    }
    pub(crate) fn publish(self, expected: Option<&Revision>) -> Result<Revision> {
        let p = &self.dest;
        let (d, id) = parent(p)?;
        let stage = revision(&self.path)?;
        if id != self.parent
            || stage.id != self.id
            || stage.links != 1
            || stage.digest != self.digest
        {
            return Err(Error::Conflict);
        }
        candidate(p, expected)?;
        let _guard = if let Some(r) = expected {
            let f = open(p)?;
            exclusive(&f)?;
            if read(&f, None)? != *r || regular(&open(p)?)? != r.id {
                return Err(Error::Conflict);
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                let old = f.metadata()?;
                let staged = open(&self.path)?;
                let new = staged.metadata()?;
                if old.uid() != new.uid() || old.gid() != new.gid() {
                    return Err(Error::Metadata);
                }
                staged.set_permissions(old.permissions())?;
                staged.sync_all()?;
            }
            Some(f)
        } else {
            None
        };
        if dir(d)? != id || regular(&open(&self.path)?)? != self.id {
            return Err(Error::Conflict);
        }
        if expected.is_some() {
            fs::rename(&self.path, p)?
        } else {
            fs::hard_link(&self.path, p)?;
            fs::remove_file(&self.path).map_err(|_| Error::Uncertain)?
        }
        sync_dir(d).map_err(|_| Error::Uncertain)?;
        let r = revision(p).map_err(|_| Error::Uncertain)?;
        if r.id != self.id || r.digest != self.digest || r.links != 1 {
            return Err(Error::Uncertain);
        }
        Ok(r)
    }
}

#[test]
fn cancel_each_read_pass_and_reject_a_concurrent_writer() -> Result<()> {
    let path = std::env::temp_dir()
        .canonicalize()?
        .join(format!("axiom-read-{:032x}", random()?));
    let mut writer = options().create_new(true).write(true).open(&path)?;
    let size = 96 * 1024;
    writer.write_all(&vec![b'a'; size])?;
    let len = size as u64;
    for start in [0, len] {
        let mut last = 0;
        let result = load_limit(&path, None, len, |done, total| {
            assert_eq!(total, 2 * len);
            assert!(done >= last && done <= last + 32768);
            last = done;
            if done > start {
                return Err(Error::Cancelled);
            }
            Ok(())
        });
        assert!(matches!(result, Err(Error::Cancelled)));
        assert!(last > start && last < start + len);
    }

    // Modify through the original handle between passes without changing length.
    let mut halfway = false;
    let result = load_limit(&path, None, len, |done, _| {
        if done == len {
            if halfway {
                use std::io::Seek;
                writer.rewind()?;
                writer.write_all(b"b")?;
            }
            halfway = true;
        }
        Ok(())
    });
    assert!(matches!(result, Err(Error::Conflict)));
    let id = regular(&writer)?;
    drop(writer);
    assert_eq!(regular(&open(&path)?)?, id);
    fs::remove_file(path)?;
    Ok(())
}
