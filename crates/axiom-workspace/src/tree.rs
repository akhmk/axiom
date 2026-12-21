use super::*;
use std::{
    collections::{BTreeMap, HashSet},
    fs::{self, ReadDir},
    io::Read,
    time::SystemTime,
};
/// Decision owned by the host. Never read from repository metadata.
#[derive(Default, PartialEq, Eq, Clone, Copy, Debug)]
pub enum Trust {
    /// No grant yet.
    #[default]
    Unknown,
    /// Inspect only, except explicit direct user document operations.
    Untrusted,
    /// Allows separately authorized workspace changes.
    Trusted,
    /// Administrative denial.
    Restricted,
}
/// Stable identity within one workspace.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Root(pub u128);
/// Ordered approved directories. Changes invalidate trust.
#[derive(Clone)]
pub struct Roots {
    pub(crate) items: Vec<(Root, PathBuf, FileId, Rules)>,
    pub(crate) trust: Trust,
}
impl Roots {
    pub(crate) fn empty() -> Self {
        Self {
            items: vec![],
            trust: Trust::Unknown,
        }
    }
    /// Root order is preserved for display and sessions.
    pub fn iter(&self) -> impl Iterator<Item = (Root, &Path)> {
        self.items.iter().map(|(r, p, ..)| (*r, p.as_path()))
    }
    /// Trust is separate from configuration.
    pub fn trust(&self) -> Trust {
        self.trust
    }
    /// Display membership only. Authorization independently checks physical roots.
    pub fn member(&self, path: &Path) -> Option<Root> {
        self.iter()
            .filter(|(_, p)| path.starts_with(p))
            .max_by_key(|(_, p)| p.components().count())
            .map(|x| x.0)
    }
    pub(crate) fn add(&mut self, k: Root, p: &Path, rules: Rules) -> Result<()> {
        if self.items.len() >= 64 {
            return Err(Error::Limit);
        }
        let id = disk::dir(p)?;
        let p = fs::canonicalize(p)?;
        if disk::dir(&p)? != id
            || self
                .items
                .iter()
                .any(|(r, _, other, _)| *other == id || k == *r)
        {
            return Err(Error::Alias);
        }
        self.items.push((k, p, id, rules));
        self.trust = Trust::Unknown;
        Ok(())
    }
    fn get(&self, k: Root) -> Result<&(Root, PathBuf, FileId, Rules)> {
        if self.trust == Trust::Restricted {
            return Err(Error::Denied);
        }
        let entry = self.items.iter().find(|e| e.0 == k).ok_or(Error::Missing)?;
        if disk::dir(&entry.1)? != entry.2 {
            return Err(Error::Conflict);
        }
        Ok(entry)
    }
    /// Resolve a relative path, allowing only a missing last component.
    pub fn resolve(&self, k: Root, rel: &Path) -> Result<PathBuf> {
        disk::legal(rel)?;
        if rel
            .components()
            .any(|c| !matches!(c, std::path::Component::Normal(_)))
        {
            return Err(Error::Path);
        }
        let p = self.get(k)?.1.join(rel);
        disk::parent(&p)?;
        match fs::symlink_metadata(&p) {
            Ok(m) if disk::link(&m) => Err(Error::Kind),
            Ok(_) => Ok(p),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(p),
            Err(e) => Err(e.into()),
        }
    }
    /// Lazy bounded traversal. Pass no filters for explicit explorer access.
    pub fn walk(&self, k: Root, recursive: bool, filtered: bool, limit: usize) -> Result<Walk> {
        let (_, base, id, rules) = self.get(k)?;
        if limit > 1_000_000 {
            return Err(Error::Limit);
        }
        Ok(Walk {
            base: base.clone(),
            stack: vec![Frame::new(base, filtered)?],
            seen: HashSet::from([*id]),
            recursive,
            filtered,
            rules: rules.clone(),
            left: limit,
        })
    }
}
/// Bounded basename-only subset. Later rules win. A single star may match any substring.
#[derive(Default, Clone)]
pub struct Rules(pub(crate) Vec<(String, bool)>);
impl Rules {
    /// Parse UTF-8 literal or single-star basename rules with optional ! negation.
    pub fn parse(s: &str) -> Result<Self> {
        if s.len() > 16384 {
            return Err(Error::Limit);
        }
        let mut rules = vec![];
        for l in s
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            let pattern = l.strip_prefix('!').unwrap_or(l).trim_end_matches('/');
            if pattern.is_empty()
                || pattern.len() > 256
                || pattern.contains(['/', '\\', '[', ']', '?', '\0'])
                || pattern.matches('*').count() > 1
                || rules.len() >= 128
            {
                return Err(Error::Config);
            }
            rules.push((pattern.to_owned(), !l.starts_with('!')))
        }
        if rules
            .iter()
            .map(|(s, b)| s.len() + 1 + usize::from(!b))
            .sum::<usize>()
            > 16384
        {
            return Err(Error::Limit);
        }
        Ok(Self(rules))
    }
    /// None means no applicable rule.
    pub fn matches(&self, name: &str) -> Option<bool> {
        self.0
            .iter()
            .rev()
            .find(|(p, _)| match p.split_once('*') {
                Some((a, b)) => {
                    name.len() >= a.len() + b.len() && name.starts_with(a) && name.ends_with(b)
                }
                None => p == name,
            })
            .map(|x| x.1)
    }
}
/// Inert version-one manifest. Roots are indexes into a host-approved directory list.
pub struct Manifest(Vec<(usize, Rules)>);
impl Manifest {
    /// First line AXIOM1. Next lines contain a decimal root index, tab and comma-separated exclusions.
    pub fn parse(s: &str) -> Result<Self> {
        if s.len() > 65536 {
            return Err(Error::Limit);
        }
        let mut lines = s.lines();
        if lines.next() != Some("AXIOM1") {
            return Err(Error::Config);
        }
        let mut entries = vec![];
        for l in lines {
            let (a, b) = l.split_once('\t').ok_or(Error::Config)?;
            let i = a.parse::<usize>().map_err(|_| Error::Config)?;
            if i >= 64 || entries.len() >= 64 || entries.iter().any(|(k, _)| *k == i) {
                return Err(Error::Config);
            }
            entries.push((i, Rules::parse(&b.replace(',', "\n"))?))
        }
        Ok(Self(entries))
    }
    /// Validate all native roots before returning a fresh untrusted set.
    pub fn resolve(self, approved: &[PathBuf]) -> Result<Roots> {
        let mut roots = Roots::empty();
        for (i, rules) in self.0 {
            roots.add(
                Root(random()?),
                approved.get(i).ok_or(Error::Config)?,
                rules,
            )?
        }
        Ok(roots)
    }
}
struct Frame {
    iter: ReadDir,
    rules: Rules,
}
impl Frame {
    fn new(p: &Path, filtered: bool) -> Result<Self> {
        let mut rules = Rules::default();
        if filtered {
            match disk::open(&p.join(".gitignore")) {
                Ok(f) => {
                    disk::single(&f)?;
                    let mut s = String::new();
                    f.take(16385).read_to_string(&mut s)?;
                    rules = Rules::parse(&s)?
                }
                Err(Error::Io(io::ErrorKind::NotFound, _)) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(Self {
            iter: fs::read_dir(p)?,
            rules,
        })
    }
}
/// Shallow metadata. No link traversal.
pub struct Entry {
    /// Relative native name.
    pub path: PathBuf,
    /// Directory flag.
    pub directory: bool,
    /// Logical bytes.
    pub bytes: u64,
    /// Last write time if supported.
    pub modified: Option<SystemTime>,
}
/// Bounded DFS. Errors indicate incomplete discovery.
pub struct Walk {
    base: PathBuf,
    stack: Vec<Frame>,
    seen: HashSet<FileId>,
    recursive: bool,
    filtered: bool,
    rules: Rules,
    left: usize,
}
impl Walk {
    /// Check cancellation between entries, including excluded entries.
    pub fn step(&mut self, mut cancelled: impl FnMut() -> bool) -> Result<Option<Entry>> {
        loop {
            if cancelled() {
                return Err(Error::Cancelled);
            }
            let Some(frame) = self.stack.last_mut() else {
                return Ok(None);
            };
            let Some(item) = frame.iter.next() else {
                self.stack.pop();
                continue;
            };
            if self.left == 0 {
                self.stack.clear();
                return Err(Error::Limit);
            }
            self.left -= 1;
            let item = item?;
            if self.filtered
                && item.file_name().to_str().is_some_and(|s| {
                    self.rules
                        .matches(s)
                        .or_else(|| self.stack.iter().rev().find_map(|f| f.rules.matches(s)))
                        .unwrap_or(false)
                })
            {
                continue;
            }
            let p = item.path();
            let m = item.metadata()?;
            if disk::link(&m) || (!m.is_dir() && !m.is_file()) {
                continue;
            }
            if self.recursive && m.is_dir() {
                let id = disk::dir(&p)?;
                if !self.seen.insert(id) {
                    continue;
                }
                if self.stack.len() >= 64 || self.seen.len() > 65536 {
                    return Err(Error::Limit);
                }
                self.stack.push(Frame::new(&p, self.filtered)?)
            }
            return Ok(Some(Entry {
                path: p
                    .strip_prefix(&self.base)
                    .map_err(|_| Error::Path)?
                    .to_owned(),
                directory: m.is_dir(),
                bytes: m.len(),
                modified: m.modified().ok(),
            }));
        }
    }
}
/// Coalesced route to recheck. Rename is removal plus addition.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Route(pub Root, pub PathBuf);
type Listing = BTreeMap<PathBuf, (bool, u64, Option<SystemTime>)>;
/// Bounded, timer-driven watcher for selected shallow directories. Feed optional OS hints too.
#[derive(Default)]
pub struct Watcher {
    scans: BTreeMap<Route, Listing>,
    pending: BTreeMap<Route, u64>,
    overflow: bool,
}
/// Overflow requires a full reconciliation of watched roots and open documents.
pub enum Events {
    /// Ordered invalidations.
    Changed(Vec<Route>),
    /// Lost or ambiguous events.
    Rescan,
}
impl Watcher {
    /// Debounce from first hint. Never infer the final state from order.
    pub fn hint(&mut self, route: Route, now: u64) {
        if self.overflow {
            return;
        }
        if self.pending.len() >= 4096 || disk::legal(&route.1).is_err() || route.1.is_absolute() {
            self.overflow = true;
            self.pending.clear();
            return;
        }
        self.pending.entry(route).or_insert(now);
    }
    /// First poll establishes baseline. Recheck active document digests separately.
    pub fn poll(&mut self, roots: &Roots, route: Route, now: u64) -> Result<()> {
        let result = self.scan(roots, route, now);
        if result.is_err() {
            self.overflow = true
        }
        result
    }
    fn scan(&mut self, roots: &Roots, route: Route, now: u64) -> Result<()> {
        if self.scans.len() >= 32 && !self.scans.contains_key(&route) {
            return Err(Error::Limit);
        }
        let base = if route.1.as_os_str().is_empty() {
            roots.get(route.0)?.1.clone()
        } else {
            roots.resolve(route.0, &route.1)?
        };
        disk::dir(&base)?;
        let mut map = BTreeMap::new();
        for (i, entry) in fs::read_dir(base)?.enumerate() {
            if i >= 8192 {
                return Err(Error::Limit);
            }
            let entry = entry?;
            let m = entry.metadata()?;
            if !disk::link(&m) {
                map.insert(
                    route.1.join(entry.file_name()),
                    (m.is_dir(), m.len(), m.modified().ok()),
                );
            }
        }
        if let Some(old) = self.scans.remove(&route) {
            for key in map.keys().chain(old.keys()) {
                if map.get(key) != old.get(key) {
                    self.hint(Route(route.0, key.clone()), now)
                }
            }
        }
        self.scans.insert(route, map);
        Ok(())
    }
    /// Deliver after 50 ms or immediately request reconciliation on overflow.
    pub fn drain(&mut self, now: u64) -> Events {
        if std::mem::take(&mut self.overflow) {
            self.pending.clear();
            return Events::Rescan;
        }
        let mut ready = vec![];
        self.pending.retain(|key, t| {
            if now.saturating_sub(*t) >= 50 {
                ready.push(key.clone());
                false
            } else {
                true
            }
        });
        Events::Changed(ready)
    }
}
