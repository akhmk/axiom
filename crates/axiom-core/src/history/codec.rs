//! Schema 1. All integers are little endian. No platform layouts or executable data.
use super::*;
use crate::{
    Affinity, Byte, MAX_BYTES, MAX_EDITS, Scalar,
    cursor::{Endpoint, Selection, SelectionId},
};
use patch::Patch;
const MAGIC: &[u8; 8] = b"AXHIST01";
// Standard Adler-32 for accidental damage only. Authentication is a host obligation.
fn checksum(bytes: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for chunk in bytes.chunks(5552) {
        for &n in chunk {
            a += u32::from(n);
            b += a
        }
        a %= 65521;
        b %= 65521;
    }
    (b << 16) | a
}
struct Encoder {
    out: Vec<u8>,
    max: usize,
}
impl Encoder {
    fn raw(&mut self, v: &[u8]) -> Result<()> {
        if v.len() > self.max - self.out.len() {
            return Err(Fault::Limit);
        }
        self.out.extend_from_slice(v);
        Ok(())
    }
    fn num(&mut self, n: u64) -> Result<()> {
        self.raw(&n.to_le_bytes())
    }
    fn len(&mut self, n: usize) -> Result<()> {
        self.raw(&u32::try_from(n).map_err(|_| Fault::Limit)?.to_le_bytes())
    }
    fn blob(&mut self, s: &str) -> Result<()> {
        self.len(s.len())?;
        self.raw(s.as_bytes())
    }
    fn selection(&mut self, s: &SelectionSet) -> Result<()> {
        self.len(s.limit())?;
        self.num(s.watermark())?;
        self.len(s.cursors().len())?;
        self.len(
            s.cursors()
                .iter()
                .position(|c| c.id == s.primary().id)
                .ok_or(Fault::Corrupt)?,
        )?;
        for c in s.cursors() {
            self.num(c.id.0)?;
            for end in [c.selection.anchor, c.selection.head] {
                self.len(end.byte.0)?;
                self.raw(&[u8::from(end.affinity == Affinity::Right)])?
            }
            self.len(c.preferred.map_or(0, |p| p.0 + 1))?;
        }
        Ok(())
    }
}
pub(super) fn encode(t: &Timeline<'_>, generation: u64, max: usize) -> Result<Vec<u8>> {
    image(
        t.key,
        [generation, t.root.0, t.current.0, t.high],
        &t.checkpoint,
        t.nodes
            .iter()
            .map(|(&id, v)| (id, v.selected, v.body.as_deref())),
        max,
    )
}
pub(super) fn image<'a>(
    key: Key,
    header: [u64; 4],
    base: &Snapshot,
    nodes: impl ExactSizeIterator<Item = (NodeId, Option<NodeId>, Option<&'a Entry>)>,
    max: usize,
) -> Result<Vec<u8>> {
    let mut e = Encoder {
        out: Vec::new(),
        max,
    };
    e.raw(MAGIC)?;
    for id in [key.workspace, key.document, key.history] {
        e.raw(&id.to_le_bytes())?
    }
    for n in header {
        e.num(n)?
    }
    e.len(base.len_bytes())?;
    for chunk in base.chunks() {
        e.raw(chunk.as_bytes())?
    }
    e.len(nodes.len())?;
    for (id, selected, body) in nodes {
        e.num(id.0)?;
        e.num(selected.map_or(0, |child| child.0))?;
        let Some(body) = body else { continue };
        let m = body.meta;
        e.num(body.parent.0)?;
        e.num(m.first)?;
        e.num(m.last)?;
        e.num(m.view.0)?;
        e.raw(&[match m.source {
            Source::Keyboard => 0,
            Source::Pointer => 1,
            Source::Assistive => 2,
            Source::Palette => 3,
            Source::Internal => 4,
            _ => return Err(Fault::Corrupt),
        }])?;
        if let Some(tx) = m.transaction {
            e.raw(&[1])?;
            e.raw(&tx.0.to_le_bytes())?
        } else {
            e.raw(&[0])?
        }
        e.blob(m.command)?;
        e.selection(&body.before)?;
        e.selection(&body.after)?;
        e.len(body.batches.len())?;
        for batch in &body.batches {
            e.len(batch.0.len())?;
            for p in &batch.0 {
                e.len(p.old)?;
                e.len(p.new)?;
                e.blob(&p.removed)?;
                e.blob(&p.inserted)?;
            }
        }
    }
    let sum = checksum(&e.out);
    e.raw(&sum.to_le_bytes())?;
    Ok(e.out)
}
struct Decoder<'a> {
    data: &'a [u8],
    left: usize,
}
impl<'a> Decoder<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (head, rest) = self.data.split_at_checked(n).ok_or(Fault::Corrupt)?;
        self.data = rest;
        Ok(head)
    }
    fn fixed<const N: usize>(&mut self) -> Result<[u8; N]> {
        self.take(N)?.try_into().map_err(|_| Fault::Corrupt)
    }
    fn byte(&mut self) -> Result<u8> {
        Ok(self.fixed::<1>()?[0])
    }
    fn num(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.fixed()?))
    }
    fn len(&mut self, max: usize) -> Result<usize> {
        let n = u32::from_le_bytes(self.fixed()?) as usize;
        if n > max {
            return Err(Fault::Limit);
        }
        Ok(n)
    }
    fn count<T>(&mut self, max: usize) -> Result<usize> {
        let n = self.len(max)?;
        if n == 0 || n > self.data.len() {
            return Err(Fault::Corrupt);
        }
        self.charge(n.checked_mul(size_of::<T>()).ok_or(Fault::Limit)?)?;
        Ok(n)
    }
    fn charge(&mut self, n: usize) -> Result<()> {
        self.left = self.left.checked_sub(n).ok_or(Fault::Limit)?;
        Ok(())
    }
    fn string(&mut self, max: usize) -> Result<&'a str> {
        let n = self.len(max)?;
        std::str::from_utf8(self.take(n)?).map_err(|_| Fault::Corrupt)
    }
    fn owned(&mut self) -> Result<String> {
        let s = self.string(MAX_BYTES)?;
        self.charge(s.len())?;
        Ok(s.to_owned())
    }
    fn end(&mut self) -> Result<Endpoint> {
        Ok(Endpoint {
            byte: Byte(self.len(MAX_BYTES)?),
            affinity: match self.byte()? {
                0 => Affinity::Left,
                1 => Affinity::Right,
                _ => return Err(Fault::Corrupt),
            },
        })
    }
    fn selection(&mut self, v: Version) -> Result<SelectionSet> {
        let limit = self.len(MAX_EDITS)?;
        let next = self.num()?;
        let n = self.count::<Cursor>(limit)?;
        let primary = self.len(n - 1)?;
        let mut entries = Vec::with_capacity(n);
        for _ in 0..n {
            let id = SelectionId(self.num()?);
            let selection = Selection {
                anchor: self.end()?,
                head: self.end()?,
            };
            let preferred = self.len(MAX_BYTES + 1)?.checked_sub(1).map(Scalar);
            entries.push(Cursor {
                id,
                selection,
                preferred,
            });
        }
        SelectionSet::recorded(v, entries, primary, next, limit).map_err(|_| Fault::Corrupt)
    }
    fn body(&mut self, t: &Timeline<'_>) -> Result<Entry> {
        self.charge(ENTRY_CHARGE)?;
        let parent = NodeId(self.num()?);
        let (first, last, view) = (self.num()?, self.num()?, ViewId(self.num()?));
        let source = match self.byte()? {
            0 => Source::Keyboard,
            1 => Source::Pointer,
            2 => Source::Assistive,
            3 => Source::Palette,
            4 => Source::Internal,
            _ => return Err(Fault::Corrupt),
        };
        let transaction = match self.byte()? {
            0 => None,
            1 => Some(TransactionId(u128::from_le_bytes(self.fixed()?))),
            _ => return Err(Fault::Corrupt),
        };
        let name = self.string(128)?;
        let command = if name == "host.batch" && source == Source::Internal {
            "host.batch"
        } else {
            let d = t.registry.lookup(name).map_err(|_| Fault::Corrupt)?;
            if d.effect() != crate::command::Effect::Edit
                || !name.starts_with("editor.")
                || name.starts_with("editor.history.")
            {
                return Err(Fault::Corrupt);
            }
            d.id
        };
        let before = self.selection(t.buffer.version())?;
        let after = self.selection(t.buffer.version())?;
        let steps = self.count::<Batch>(t.limits.steps)?;
        let mut batches = Vec::with_capacity(steps);
        for _ in 0..steps {
            let k = self.count::<Patch>(MAX_EDITS)?;
            let mut patches = Vec::with_capacity(k);
            for _ in 0..k {
                patches.push(Patch {
                    old: self.len(MAX_BYTES)?,
                    new: self.len(MAX_BYTES)?,
                    removed: self.owned()?,
                    inserted: self.owned()?,
                })
            }
            batches.push(Batch(patches))
        }
        Ok(Entry {
            parent,
            meta: Info {
                command,
                source,
                view,
                first,
                last,
                transaction,
                steps,
            },
            before,
            after,
            batches,
        })
    }
}
pub(super) fn pack(set: &SelectionSet) -> Result<Vec<u8>> {
    let mut e = Encoder {
        out: Vec::new(),
        max: 4 << 20,
    };
    e.selection(set)?;
    Ok(e.out)
}
pub(super) fn unpack(s: &Snapshot, bytes: &[u8]) -> Result<SelectionSet> {
    if bytes.len() > 4 << 20 {
        return Err(Fault::Limit);
    }
    let mut d = Decoder {
        data: bytes,
        left: 8 << 20,
    };
    let set = d.selection(s.version())?;
    if !d.data.is_empty() {
        return Err(Fault::Corrupt);
    }
    Ok(set.restore(s, &set)?)
}
pub(super) fn inspect(bytes: &[u8], key: Key) -> Result<u64> {
    if bytes.len() < 8 {
        return Err(Fault::Corrupt);
    }
    if &bytes[..8] != MAGIC {
        return Err(if bytes.starts_with(b"AXHIST") {
            Fault::Schema
        } else {
            Fault::Corrupt
        });
    }
    let (payload, tail) = bytes.split_at(bytes.len() - 4);
    if tail != checksum(payload).to_le_bytes() {
        return Err(Fault::Corrupt);
    }
    let mut d = Decoder {
        data: &payload[8..],
        left: 0,
    };
    for id in [key.workspace, key.document, key.history] {
        if d.fixed::<16>()? != id.to_le_bytes() {
            return Err(Fault::Identity);
        }
    }
    let generation = d.num()?;
    if generation == 0 {
        return Err(Fault::Corrupt);
    }
    Ok(generation)
}
pub(super) fn install(t: &mut Timeline<'_>, bytes: &[u8]) -> Result<()> {
    inspect(bytes, t.key)?;
    if t.high != 0 || t.groups() != 0 {
        return Err(Fault::Conflict);
    }
    let mut d = Decoder {
        data: &bytes[64..bytes.len() - 4],
        left: t.limits.bytes,
    };
    let root = NodeId(d.num()?);
    let current = NodeId(d.num()?);
    let high = d.num()?;
    let checkpoint = TextBuffer::from_text(d.string(MAX_BYTES)?)?.snapshot();
    let n = d.len(t.limits.groups + 1)?;
    let mut nodes: BTreeMap<NodeId, Vertex> = BTreeMap::new();
    for i in 0..n {
        let id = NodeId(d.num()?);
        let selected = match d.num()? {
            0 => None,
            n => Some(NodeId(n)),
        };
        if id.0 > high || nodes.last_key_value().is_some_and(|(last, _)| *last >= id) {
            return Err(Fault::Corrupt);
        }
        let body = if i == 0 {
            if id != root {
                return Err(Fault::Corrupt);
            }
            None
        } else {
            let e = d.body(t)?;
            nodes
                .get_mut(&e.parent)
                .ok_or(Fault::Corrupt)?
                .children
                .insert(id);
            Some(Arc::new(e))
        };
        nodes.insert(
            id,
            Vertex {
                body,
                selected,
                children: BTreeSet::new(),
            },
        );
    }
    if !d.data.is_empty() {
        return Err(Fault::Corrupt);
    }
    let mut candidate = Timeline::new(t.registry, t.key, t.buffer.stage(), t.limits)?;
    candidate.nodes = nodes;
    candidate.root = root;
    candidate.current = current;
    candidate.high = high;
    candidate.checkpoint = checkpoint;
    candidate.used = t.limits.bytes - d.left;
    candidate.validate().map_err(|e| {
        if e == Fault::Conflict {
            e
        } else {
            Fault::Corrupt
        }
    })?;
    // Invalidate any commands prepared before reopening without changing text.
    let mut views = t.stages();
    for view in views.values_mut() {
        view.restore_view(t.snapshot(), &view.view().clone())?
    }
    candidate.views = views;
    *t = candidate;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_active_node_and_preferred_child_fail_even_with_valid_checksum() -> Result<()> {
        let registry = Registry::with_history()?;
        let key = Key {
            workspace: 1,
            document: 2,
            history: 3,
        };
        let mut t = Timeline::new(&registry, key, TextBuffer::new()?, Limits::default())?;
        let image = encode(&t, 1, 1024)?;
        let original = t.snapshot().version();
        // Empty root checkpoint. The active ID follows the generation and
        // root. The preferred child follows both lengths and the vertex ID.
        for offset in [72, 104] {
            let mut bad = image.clone();
            bad[offset] = 1;
            let n = bad.len() - 4;
            let sum = checksum(&bad[..n]);
            bad[n..].copy_from_slice(&sum.to_le_bytes());
            assert_eq!(install(&mut t, &bad), Err(Fault::Corrupt));
            assert_eq!(t.snapshot().version(), original);
            t.validate()?;
        }
        Ok(())
    }
}
