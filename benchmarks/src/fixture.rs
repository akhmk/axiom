use crate::platform::free_disk;
use std::{
    fs::{self, File},
    io::{self, BufWriter, Write},
    path::Path,
    time::{Duration, Instant},
};
const MIB: u64 = 1024 * 1024;
pub(crate) fn next(s: &mut u64) -> u64 {
    *s = s
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *s
}
fn blocks(kind: &str) -> io::Result<&'static [&'static str]> {
    let v: &[&str] = match kind {
        "ascii" => &["alpha beta 123\n", "lorem ipsum\n"],
        "unicode" => &["é中𝄞\n", "λЖあ\n"],
        "multilingual" => &["Қазақша Русский العربية\n", "日本語 Ελληνικά हिन्दी\n"],
        "emoji" => &["👩‍💻👍🏽\n", "🇰🇿🦀\n"],
        "combining" => &["e\u{301}a\u{308}\n", "n\u{303}o\u{302}\n"],
        "eol" => &["a\r\nb\nc\r", "x\ny\r\n"],
        "long" => &["xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"],
        "short" => &["a\n", "\n"],
        "source" => &[
            "pub fn example(x: usize) -> usize { x + 1 }\n",
            "// deterministic synthetic source\n",
        ],
        "nested" => &["((((((((((((((((((((((((x))))))))))))))))))))))))\n"],
        "empty" => &[""],
        _ => return Err(io::Error::other("unknown fixture kind")),
    };
    Ok(v)
}
pub(crate) fn stream(
    w: &mut impl Write,
    kind: &str,
    size: u64,
    mut seed: u64,
    end: Instant,
) -> io::Result<()> {
    let choices = blocks(kind)?;
    if kind == "empty" && size > 0 {
        return Err(io::Error::other("empty fixture must be zero bytes"));
    }
    let mut remaining = size;
    let mut chunk = Vec::with_capacity(65536);
    while remaining > 0 {
        if Instant::now() > end {
            return Err(io::Error::other("fixture timed out"));
        }
        chunk.clear();
        while chunk.len() < 65536 && remaining > 0 {
            let piece = choices[(next(&mut seed) >> 32) as usize % choices.len()].as_bytes();
            if piece.len() as u64 <= remaining {
                chunk.extend_from_slice(piece);
                remaining -= piece.len() as u64;
            } else {
                chunk.resize(chunk.len() + remaining as usize, b' ');
                remaining = 0;
            }
        }
        w.write_all(&chunk)?;
    }
    w.flush()
}
pub(crate) fn generate(
    kind: &str,
    size: u64,
    seed: u64,
    path: &Path,
    stress: bool,
) -> io::Result<()> {
    let tree = kind == "tree";
    if !tree {
        blocks(kind)?;
    }
    if size
        > if tree {
            if stress { 10000 } else { 128 }
        } else if stress {
            1024 * MIB
        } else {
            10 * MIB
        }
    {
        return Err(io::Error::other("fixture exceeds explicit mode cap"));
    }
    if kind == "empty" && size != 0 {
        return Err(io::Error::other("empty fixture requires size zero"));
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let bytes = if tree { size * 8192 } else { size };
    if free_disk(parent)? < bytes + 128 * MIB {
        return Err(io::Error::other("not enough scratch space"));
    }
    let end = Instant::now() + Duration::from_secs(if stress { 120 } else { 15 });
    if tree {
        fs::create_dir(path)?;
        let mut owned_files = Vec::new();
        let mut owned_dirs = Vec::new();
        let outcome = (|| -> io::Result<()> {
            for n in 0..size {
                let sub = path.join(format!("d{:03}", n / 100));
                if n % 100 == 0 {
                    fs::create_dir(&sub)?;
                    owned_dirs.push(sub.clone());
                }
                let out = sub.join(format!("f{n:05}.rs"));
                let file = File::create_new(&out)?;
                owned_files.push(out);
                let mut w = BufWriter::new(file);
                stream(&mut w, "source", 4096, seed.wrapping_add(n), end)?;
            }
            Ok(())
        })();
        if outcome.is_err() {
            for p in owned_files.iter().rev() {
                let _ = fs::remove_file(p);
            }
            for p in owned_dirs.iter().rev() {
                let _ = fs::remove_dir(p);
            }
            let _ = fs::remove_dir(path);
        }
        outcome
    } else {
        let f = File::create_new(path)?;
        let r = stream(&mut BufWriter::new(f), kind, size, seed, end);
        if r.is_err() {
            let _ = fs::remove_file(path);
        }
        r
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_seeded_valid_utf8() -> io::Result<()> {
        for k in [
            "ascii",
            "unicode",
            "multilingual",
            "emoji",
            "combining",
            "eol",
            "long",
            "short",
            "source",
            "nested",
            "empty",
        ] {
            let mut a = Vec::new();
            let end = Instant::now() + Duration::from_secs(2);
            let n = if k == "empty" { 0 } else { 1009 };
            let mut b = Vec::new();
            stream(&mut a, k, n, 19, end)?;
            stream(&mut b, k, n, 19, end)?;
            assert_eq!(a, b);
            assert_eq!(a.len(), n as usize);
            assert!(std::str::from_utf8(&a).is_ok());
        }
        let mut c = Vec::new();
        stream(
            &mut c,
            "long",
            4,
            0,
            Instant::now() + Duration::from_secs(1),
        )?;
        assert_eq!(c, b"    ");
        Ok(())
    }
    #[test]
    fn admission() {
        assert!(generate("tree", 10001, 1, Path::new("."), true).is_err());
        assert!(generate("ascii", 11 * MIB, 1, Path::new("."), false).is_err());
        assert!(
            stream(
                &mut vec![],
                "ascii",
                100,
                1,
                Instant::now() - Duration::from_secs(1)
            )
            .is_err()
        );
    }
}
