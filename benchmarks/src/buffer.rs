//! In-process text component measurements. Separate from CLI schema v1.
use crate::{fixture, platform, stats};
use axiom_core::{Byte, Edit, Line, Scalar, Snapshot, TextBuffer};
use std::{
    hint::black_box,
    io::{self, Error},
    time::{Duration, Instant},
};

const MIB: usize = 1 << 20;
const SEED: u64 = 1901;
type Result<T> = io::Result<T>;
fn require(ok: bool) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Error::other("buffer oracle mismatch"))
    }
}
fn check(s: &Snapshot, expected: &str) -> Result<()> {
    require(
        s.chunks().flat_map(str::bytes).eq(expected.bytes())
            && s.line_count() == expected.matches('\n').count() + 1,
    )
}
fn observe(stage: &str, s: &Snapshot) -> Result<()> {
    let m = platform::snapshot(std::process::id(), Instant::now() + Duration::from_secs(15))?;
    println!(
        "memory\t{stage}\t{}\t{}\t{m:?}",
        s.len_bytes(),
        s.leaf_capacity()
    );
    Ok(())
}
fn memory() -> Result<()> {
    println!(
        "sizes\towner={}\tsnapshot={}\tchange={}",
        size_of::<TextBuffer>(),
        size_of::<Snapshot>(),
        size_of::<axiom_core::Change>()
    );
    let mut b = TextBuffer::new().map_err(Error::other)?;
    observe("empty", b.view())?;
    b.append(b.version(), &"a".repeat(1024))
        .map_err(Error::other)?;
    observe("small", b.view())?;
    b = TextBuffer::from_reader(io::repeat(b'x').take(100 * MIB as u64)).map_err(Error::other)?;
    observe("large", b.view())?;
    let mut held = Vec::with_capacity(64);
    let mut seed = SEED;
    for i in 0..4096 {
        if i % 64 == 0 {
            held.push(b.snapshot())
        }
        // The synthetic text has no CRLF. Each insertion adds one scalar but two bytes.
        let index = fixture::next(&mut seed) as usize % (100 * MIB + i);
        let at = b.view().from_scalar(Scalar(index)).map_err(Error::other)?;
        b.insert(b.version(), at, "λ").map_err(Error::other)?;
    }
    observe("edited_64", b.view())?;
    let edits: Vec<_> = (0..4096)
        .map(|i| Edit {
            range: Byte(i)..Byte(i),
            text: "x",
        })
        .collect();
    // Batch on fresh ASCII so every supplied boundary is valid.
    let mut batch = TextBuffer::from_text(&"a".repeat(8192)).map_err(Error::other)?;
    let delta = batch
        .apply_edits(batch.version(), &edits)
        .map_err(Error::other)?;
    require(delta.changes().len() == 4096)?;
    observe("batch_4096", batch.view())?;
    black_box((&delta, &edits));
    b.delete(b.version(), Byte(0)..b.view().end())
        .map_err(Error::other)?;
    require(b.view().is_empty() && held[0].len_bytes() == 100 * MIB)?;
    observe("deleted_held", b.view())?;
    drop(held);
    observe("released", b.view())
}
use std::io::Read;
pub(crate) struct Case<'a> {
    pub(crate) kind: &'a str,
    pub(crate) size: usize,
    pub(crate) end: Instant,
}
impl Case<'_> {
    pub(crate) fn measure<T>(
        &self,
        name: &str,
        n: usize,
        units: usize,
        mut f: impl FnMut(usize) -> Result<(Duration, T)>,
    ) -> Result<()> {
        let mut samples = Vec::with_capacity(n);
        for i in 0..=n {
            if Instant::now() > self.end {
                return Err(Error::other("buffer deadline"));
            }
            let (elapsed, value) = f(i)?;
            black_box(value);
            if i > 0 {
                samples.push(u64::try_from(elapsed.as_nanos()).map_err(Error::other)?);
            }
        }
        let s = stats::summarize(&samples)?;
        let q = |x: Option<u64>| x.map_or_else(|| "NA".into(), |v| v.to_string());
        let rate = n as f64 * units as f64 * 1e9 / samples.iter().sum::<u64>().max(1) as f64;
        println!(
            "summary\t{}\t{}\t{name}\t{n}\t{}\t{}\t{}\t{rate:.1}",
            self.kind,
            self.size,
            s.median,
            q(s.p95),
            q(s.p99)
        );
        println!("raw_ns\t{name}\t{samples:?}");
        Ok(())
    }
    fn run(&self) -> Result<()> {
        let mut bytes = Vec::with_capacity(self.size);
        fixture::stream(&mut bytes, self.kind, self.size as u64, SEED, self.end)?;
        let text = String::from_utf8(bytes).map_err(Error::other)?;
        let size = text.len();
        let mut seed = SEED;
        let mut b = TextBuffer::from_text(&text).map_err(Error::other)?;
        check(b.view(), &text)?;
        let small = size <= 102400;
        let n = if size <= MIB { 1000 } else { 100 };
        let scans = if small {
            100
        } else if size <= MIB {
            10
        } else {
            3
        };
        self.measure("construct", scans, size, |_| {
            let start = Instant::now();
            let a = TextBuffer::from_text(black_box(&text)).map_err(Error::other)?;
            let t = start.elapsed();
            check(a.view(), &text)?;
            Ok((t, ()))
        })?;
        let s = b.snapshot();
        let mut positions = Vec::with_capacity(n + 1);
        for _ in 0..=n {
            let at = loop {
                let p = fixture::next(&mut seed) as usize % size;
                if text.is_char_boundary(p) && !text[p..].starts_with(['\r', '\n']) {
                    break p;
                }
            };
            positions.push(at);
        }
        macro_rules! timed {
            ($op:expr) => {{
                let begin = Instant::now();
                let v = black_box($op);
                (begin.elapsed(), v)
            }};
        }
        self.measure("snapshot", n, 1, |_| Ok(timed!(b.snapshot())))?;
        self.measure("clone", n, 1, |_| Ok(timed!(s.clone())))?;
        self.measure("line", n, 1, |i| {
            let line = Line(positions[i] % s.line_count());
            let (t, l) = timed!(s.line(line, true).map_err(Error::other)?);
            Ok((t, l.len_bytes()))
        })?;
        self.measure("byte", n, 1, |i| {
            let p = s.position(Byte(positions[i])).map_err(Error::other)?;
            let (t, byte) = timed!(s.from_position(p).map_err(Error::other)?);
            require(byte.0 == positions[i])?;
            Ok((t, ()))
        })?;
        self.measure("utf16_roundtrip", n, 1, |i| {
            let p = Byte(positions[i]);
            let (t, v) = timed!(
                s.utf16_position(p)
                    .and_then(|u| s.from_utf16_position(u))
                    .map_err(Error::other)?
            );
            require(p == v)?;
            Ok((t, ()))
        })?;
        self.measure("grapheme", n, 1, |i| {
            let p = Byte(positions[i]);
            let (t, v) = timed!(s.next_grapheme(p).map_err(Error::other)?);
            require(v.is_some_and(|v| v.byte() > p))?;
            Ok((t, ()))
        })?;
        self.measure("iterate", scans, size, |_| {
            let (t, len) = timed!(s.chunks().map(|part| black_box(part).len()).sum::<usize>());
            require(len == size)?;
            Ok((t, ()))
        })?;
        for (name, random) in [
            ("end_insert", false),
            ("random_insert", true),
            ("front_insert", false),
        ] {
            self.measure(name, n, 1, |i| {
                let pos = if random {
                    positions[i]
                } else if name == "front_insert" {
                    0
                } else {
                    size
                };
                let (t, _) = timed!(
                    b.insert(b.version(), Byte(pos), "z")
                        .map_err(Error::other)?
                );
                b.delete(b.version(), Byte(pos)..Byte(pos + 1))
                    .map_err(Error::other)?;
                Ok((t, ()))
            })?;
        }
        for (name, random) in [("end_delete", false), ("random_delete", true)] {
            self.measure(name, n, 1, |i| {
                let pos = if random { positions[i] } else { size };
                b.insert(b.version(), Byte(pos), "z")
                    .map_err(Error::other)?;
                let (t, _) = timed!(
                    b.delete(b.version(), Byte(pos)..Byte(pos + 1))
                        .map_err(Error::other)?
                );
                Ok((t, ()))
            })?;
        }
        self.measure("replace", n, 1, |i| {
            let at = positions[i];
            let len = text[at..]
                .chars()
                .next()
                .ok_or_else(|| Error::other("empty suffix"))?
                .len_utf8();
            let (t, _) = timed!(
                b.replace(b.version(), Byte(at)..Byte(at + len), "~")
                    .map_err(Error::other)?
            );
            b.replace(b.version(), Byte(at)..Byte(at + 1), &text[at..at + len])
                .map_err(Error::other)?;
            Ok((t, ()))
        })?;
        check(b.view(), &text)?;
        let mut base = positions[..32].to_vec();
        base.sort_unstable();
        base.dedup();
        let edits: Vec<_> = base
            .iter()
            .map(|&p| Edit {
                range: Byte(p)..Byte(p),
                text: "!",
            })
            .collect();
        self.measure("batch", 100, 1, |_| {
            let (t, changes) = timed!(b.apply_edits(b.version(), &edits).map_err(Error::other)?);
            require(changes.changes().len() == edits.len())?;
            for c in changes.changes().iter().rev() {
                b.delete(b.version(), c.new.clone()).map_err(Error::other)?;
            }
            Ok((t, ()))
        })?;
        check(b.view(), &text)?;
        if size == MIB {
            // Keep any change in tree shape out of the retention and paste cases.
            let mut mixed = TextBuffer::from_text(&text).map_err(Error::other)?;
            let edits = [
                Edit {
                    range: Byte(0)..s.end(),
                    text: &text,
                },
                Edit {
                    range: s.end()..s.end(),
                    text: "!",
                },
            ];
            self.measure("mixed_batch", 100, 1, |_| {
                let (t, delta) = timed!(
                    mixed
                        .apply_edits(mixed.version(), &edits)
                        .map_err(Error::other)?
                );
                require(
                    delta.changes().len() == 1
                        && delta.changes()[0].new == (s.end()..Byte(size + 1)),
                )?;
                mixed
                    .delete(mixed.version(), s.end()..Byte(size + 1))
                    .map_err(Error::other)?;
                Ok((t, ()))
            })?;
            check(mixed.view(), &text)?;
        }
        let mut held = Vec::with_capacity(64);
        self.measure("retain_edit", 63, 1, |_| {
            let begin = Instant::now();
            held.push(b.snapshot());
            b.append(b.version(), "!").map_err(Error::other)?;
            Ok((begin.elapsed(), ()))
        })?;
        require(held[0].len_bytes() == size && b.view().len_bytes() == size + 64)?;
        if size >= MIB {
            let paste = "z".repeat(MIB);
            let repeats = if size == MIB { 100 } else { 3 };
            self.measure("paste_mib", repeats, MIB, |_| {
                let (t, _) = timed!(
                    b.insert(b.version(), Byte(0), &paste)
                        .map_err(Error::other)?
                );
                b.delete(b.version(), Byte(0)..Byte(MIB))
                    .map_err(Error::other)?;
                Ok((t, ()))
            })?;
            self.measure("delete_mib", repeats, MIB, |_| {
                b.insert(b.version(), Byte(0), &paste)
                    .map_err(Error::other)?;
                let (t, _) = timed!(
                    b.delete(b.version(), Byte(0)..Byte(MIB))
                        .map_err(Error::other)?
                );
                Ok((t, ()))
            })?;
        }
        require(b.view().len_bytes() == size + 64)?;
        require(
            b.view()
                .slice(Byte(0)..Byte(size))
                .map_err(Error::other)?
                .chunks()
                .flat_map(str::bytes)
                .eq(text.bytes()),
        )?;
        Ok(())
    }
}
pub(crate) fn run(mode: &str) -> Result<()> {
    let end = Instant::now() + Duration::from_secs(180);
    println!(
        "AXIOM-BUFFER\t1\t{mode}\tseed={SEED}\t{}\t{}\t{}\t{}\t{}",
        env!("BUILD_TARGET"),
        env!("BUILD_RUSTC"),
        env!("PROFILE_NAME"),
        env!("BUILD_REV"),
        env!("TREE")
    );
    println!("environment\t{:?}", platform::metadata());
    if mode == "memory" {
        memory()?
    } else {
        let sizes: &[usize] = match mode {
            "stress" => &[100 * MIB],
            "smoke" => &[1024],
            _ => &[1024, 10240, 102400, MIB, 10 * MIB],
        };
        for &size in sizes {
            for kind in ["ascii", "multilingual"] {
                Case { kind, size, end }.run()?;
            }
            if size >= 10 * MIB {
                for kind in ["short", "long"] {
                    Case { kind, size, end }.run()?;
                }
            }
        }
    }
    println!("status\tpassed");
    Ok(())
}
