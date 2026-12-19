//! Public contract regressions.
use axiom_core::*;
// The 1.85 unused-dependency lint also counts other targets' dependencies.
use std::io::{self, Read};
use unicode_segmentation::UnicodeSegmentation;
use {proptest as _, ropey as _};

#[test]
fn units_and_lines() -> Result<(), Error> {
    for text in [
        "",
        "x",
        "\n",
        "\n\n",
        "\r",
        "\r\n",
        "\r\r\n",
        "a\r\nb\nc\r",
        "Русский Қазақша العربية 中文 日本語 한국어\r\n👍🏽👩‍💻🇰🇿e\u{301}",
    ] {
        let buf = TextBuffer::from_text(text)?;
        let s = buf.view();
        assert_eq!(s.lines().count(), text.matches('\n').count() + 1);
        assert_eq!(s.lines().map(|l| l.to_string()).collect::<String>(), text);
        for (i, l) in text.split('\n').enumerate() {
            let eol = i + 1 < s.line_count();
            let content = if eol {
                l.strip_suffix('\r').unwrap_or(l)
            } else {
                l
            };
            assert_eq!(s.line(Line(i), false)?.to_string(), content);
            assert_eq!(
                s.line_start(Line(i))?.0,
                text.split('\n').take(i).map(|v| v.len() + 1).sum::<usize>()
            );
            assert!(
                s.from_position(Position {
                    line: Line(i),
                    column: Byte(content.len() + 1)
                })
                .is_err()
            );
        }
        for i in 0..=text.len() {
            let b = Byte(i);
            if !text.is_char_boundary(i) {
                assert_eq!(s.check(b), Err(Error::SplitScalar(b)));
                continue;
            }
            if text[..i].ends_with('\r') && text[i..].starts_with('\n') {
                assert_eq!(s.check(b), Err(Error::SplitCrLf(b)));
                continue;
            }
            assert_eq!(s.scalar(b)?.0, text[..i].chars().count());
            assert_eq!(s.utf16(b)?.0, text[..i].encode_utf16().count());
            assert_eq!(s.from_scalar(s.scalar(b)?)?, b);
            assert_eq!(s.from_utf16(s.utf16(b)?)?, b);
            assert_eq!(s.from_position(s.position(b)?)?, b);
            assert_eq!(s.from_scalar_position(s.scalar_position(b)?)?, b);
            assert_eq!(s.from_utf16_position(s.utf16_position(b)?)?, b);
        }
        assert!(s.line(Line(s.line_count()), true).is_err());
        assert!(s.from_utf16(Utf16(usize::MAX)).is_err());
        assert!(s.from_scalar(Scalar(usize::MAX)).is_err());
    }
    let b = TextBuffer::from_text("x😀\n")?;
    assert_eq!(
        b.view().from_utf16(Utf16(2)),
        Err(Error::SplitSurrogate(Utf16(2)))
    );
    assert_eq!(
        b.view().from_position(Position {
            line: Line(1),
            column: Byte(usize::MAX)
        }),
        Err(Error::Overflow)
    );
    Ok(())
}
#[test]
fn across_chunks() -> Result<(), Error> {
    for text in [
        "e\u{301}".repeat(2500),
        "🇰🇿🇦🇷".repeat(400),
        "👩🏽‍💻".repeat(500),
        format!("x{}Z", "\u{301}".repeat(3000)),
        "क्‍ष".repeat(1100),
    ] {
        let b = TextBuffer::from_text(&text)?;
        let s = b.view();
        let ends: Vec<_> = text
            .grapheme_indices(true)
            .map(|(i, _)| i)
            .chain([text.len()])
            .collect();
        assert!(s.chunks().count() > 1);
        for w in ends.windows(2) {
            assert_eq!(
                s.next_grapheme(Byte(w[0]))?.map(|b| b.byte()),
                Some(Byte(w[1]))
            );
            assert_eq!(
                s.previous_grapheme(Byte(w[1]))?.map(|b| b.byte()),
                Some(Byte(w[0]))
            );
        }
        for (i, _) in text.char_indices() {
            assert_eq!(
                s.boundary(Byte(i))?.is_some(),
                ends.binary_search(&i).is_ok(),
                "offset {i}"
            );
        }
        assert!(s.next_grapheme(s.end())?.is_none());
        assert!(s.previous_grapheme(Byte(0))?.is_none());
    }
    Ok(())
}
#[test]
fn batch_and_mapping() -> Result<(), Error> {
    let mut b = TextBuffer::from_text("ABCDEF")?;
    let base = b.snapshot();
    let c = b.apply_edits(
        b.version(),
        &[
            Edit {
                range: Byte(5)..Byte(5),
                text: "!",
            },
            Edit {
                range: Byte(1)..Byte(3),
                text: "x",
            },
        ],
    )?;
    let s = b.view();
    assert_eq!(s.chunks().collect::<String>(), "AxDE!F");
    assert_eq!(c.after().revision(), 1);
    assert_eq!(c.changes()[1].new, Byte(4)..Byte(5));
    assert_eq!(c.inserted(s, 0)?.map(|x| x.to_string()), Some("x".into()));
    for (i, l, r) in [
        (0, 0, 0),
        (1, 1, 2),
        (2, 1, 2),
        (3, 2, 2),
        (4, 3, 3),
        (5, 4, 5),
        (6, 6, 6),
    ] {
        assert_eq!(c.map(&base, s, Byte(i), Affinity::Left)?, Byte(l));
        assert_eq!(c.map(&base, s, Byte(i), Affinity::Right)?, Byte(r));
    }
    assert!(c.map(s, s, Byte(0), Affinity::Left).is_err());
    Ok(())
}
#[test]
fn mixed_batch_keeps_unchanged_ranges_and_checks_conflicts() -> Result<(), Error> {
    let body = "Қ\r\n".repeat(2048);
    let mut b = TextBuffer::from_text(&body)?;
    let old = b.snapshot();
    let same = Edit {
        range: Byte(0)..old.end(),
        text: &body,
    };
    let inside = Edit {
        range: Byte(2)..Byte(2),
        text: "!",
    };
    assert_eq!(
        b.apply_edits(old.version(), &[same.clone(), inside]),
        Err(Error::Overlap(Byte(2)))
    );
    assert_eq!(b.version(), old.version());
    let end = old.end();
    let append = Edit {
        range: end..end,
        text: "!",
    };
    let changes = b.apply_edits(old.version(), &[append, same])?;
    assert_eq!(changes.changes().len(), 1);
    assert_eq!(changes.changes()[0].old, end..end);
    assert_eq!(changes.after().revision(), 1);
    assert_eq!(old.chunks().collect::<String>(), body);
    assert_eq!(b.view().chunks().collect::<String>(), body + "!");
    assert_eq!(
        changes.map(&old, b.view(), Byte(4), Affinity::Right)?,
        Byte(4)
    );
    Ok(())
}

#[test]
fn adjacent_replacements_form_crlf() -> Result<(), Error> {
    let mut b = TextBuffer::from_text("ab")?;
    let old = b.snapshot();
    let changes = b.apply_edits(
        old.version(),
        &[
            Edit {
                range: Byte(1)..Byte(2),
                text: "\n",
            },
            Edit {
                range: Byte(0)..Byte(1),
                text: "\r",
            },
        ],
    )?;
    let new = b.view();
    assert_eq!(new.check(Byte(1)), Err(Error::SplitCrLf(Byte(1))));
    assert_eq!(
        changes.inserted(new, 0)?.map(|s| s.to_string()),
        Some("\r".into())
    );
    assert_eq!(
        changes.inserted(new, 1)?.map(|s| s.to_string()),
        Some("\n".into())
    );
    for at in [Byte(0), Byte(1)] {
        assert_eq!(changes.map(&old, new, at, Affinity::Left)?, Byte(0));
        assert_eq!(changes.map(&old, new, at, Affinity::Right)?, Byte(2));
    }
    Ok(())
}

#[test]
fn crlf_seams() -> Result<(), Error> {
    let mut b = TextBuffer::from_text("a\rx\nb")?;
    let old = b.snapshot();
    let c = b.delete(b.version(), Byte(2)..Byte(3))?;
    assert_eq!(c.map(&old, b.view(), Byte(2), Affinity::Left)?, Byte(1));
    assert_eq!(c.map(&old, b.view(), Byte(3), Affinity::Right)?, Byte(3));
    assert_eq!(c.changes()[0].new_lines, Line(0)..Line(1));
    assert!(b.insert(b.version(), Byte(2), "z").is_err());
    b.replace(b.version(), Byte(1)..Byte(3), "\n\n")?;
    assert_eq!(b.view().line_count(), 3);
    Ok(())
}
#[test]
fn rejection_and_noops() -> Result<(), Error> {
    let mut b = TextBuffer::from_text("é\r\na")?;
    let v = b.version();
    let op = Edit {
        range: Byte(0)..Byte(2),
        text: "x",
    };
    for range in [
        Byte(4)..Byte(3),
        Byte(1)..Byte(2),
        Byte(3)..Byte(4),
        Byte(4)..Byte(usize::MAX),
        Byte(0)..Byte(2),
        Byte(0)..Byte(0),
    ] {
        assert!(
            b.apply_edits(v, &[op.clone(), Edit { range, text: "x" }])
                .is_err()
        );
    }
    assert!(matches!(
        b.append(TextBuffer::new()?.version(), "x"),
        Err(Error::Stale(..))
    ));
    assert!(matches!(
        b.apply_edits(v, &vec![op; MAX_EDITS + 1]),
        Err(Error::Limit)
    ));
    assert!(b.insert(v, Byte(0), "")?.changes().is_empty());
    assert_eq!(b.replace(v, Byte(0)..Byte(2), "é")?.before(), v);
    assert_eq!(b.version(), v);
    assert_eq!(b.view().chunks().collect::<String>(), "é\r\na");
    b.append(v, "a")?;
    assert!(b.delete(v, Byte(0)..Byte(2)).is_err());
    let v = b.version();
    let c = b.apply_edits(
        v,
        &[
            Edit {
                range: Byte(4)..Byte(5),
                text: "",
            },
            Edit {
                range: Byte(5)..Byte(5),
                text: "a",
            },
        ],
    )?;
    assert_eq!(c.after(), v);
    Ok(())
}
#[test]
fn stream_and_bytes() -> Result<(), Error> {
    struct Slow<'a>(&'a [u8], bool);
    impl Read for Slow<'_> {
        fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
            if self.1 {
                self.1 = false;
                return Err(io::ErrorKind::Interrupted.into());
            }
            self.0.read(&mut out[..1])
        }
    }
    let s = "\u{feff}é\0👨‍👩‍👦\r\n";
    assert_eq!(
        TextBuffer::from_reader(Slow(s.as_bytes(), true))?
            .view()
            .chunks()
            .collect::<String>(),
        s
    );
    for bytes in [&b"a\xf0\x90"[..], &b"a\x80"[..]] {
        assert!(matches!(
            TextBuffer::from_bytes(bytes),
            Err(Error::InvalidUtf8(1))
        ));
        assert!(matches!(
            TextBuffer::from_reader(Slow(bytes, false)),
            Err(Error::InvalidUtf8(1))
        ));
    }
    Ok(())
}
#[test]
fn independent_readers() -> Result<(), Error> {
    fn shared<T: Send + Sync>() {}
    shared::<Snapshot>();
    let mut b = TextBuffer::from_text(&"語".repeat(5000))?;
    let old = b.snapshot();
    std::thread::scope(|scope| -> Result<(), Error> {
        for _ in 0..4 {
            scope.spawn(|| {
                for _ in 0..100 {
                    assert_eq!(old.version().revision(), 0);
                    assert_eq!(old.chunks().collect::<String>(), "語".repeat(5000));
                }
            });
        }
        for _ in 0..100 {
            b.insert(b.version(), Byte(0), "🌍")?;
        }
        Ok(())
    })?;
    assert_eq!(b.version().revision(), 100);
    Ok(())
}

#[test]
fn adjacent_spans_and_combining_mark() -> Result<(), Error> {
    let mut b = TextBuffer::from_text("ab")?;
    let v = b.version();
    b.apply_edits(
        v,
        &[
            Edit {
                range: Byte(1)..Byte(2),
                text: "\u{301}",
            },
            Edit {
                range: Byte(0)..Byte(1),
                text: "e",
            },
        ],
    )?;
    assert_eq!(b.view().boundary(Byte(1))?, None);
    b.delete(b.version(), Byte(1)..Byte(3))?;
    assert_eq!(b.view().slice(Byte(0)..Byte(1))?.to_string(), "e");
    assert!(matches!(
        b.view().slice(Byte(0)..Byte(2)),
        Err(Error::ByteOutOfBounds(_))
    ));
    let mut broken = io::Cursor::new(b"abc").chain(Broken);
    struct Broken;
    impl Read for Broken {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::ErrorKind::PermissionDenied.into())
        }
    }
    assert!(matches!(
        TextBuffer::from_reader(&mut broken),
        Err(Error::Read(io::ErrorKind::PermissionDenied))
    ));
    Ok(())
}
#[test]
#[ignore = "opt-in release memory admission test"]
fn payload_limit() -> Result<(), Error> {
    let mut b = TextBuffer::from_reader(io::repeat(b'x').take(MAX_BYTES as u64))?;
    let v = b.version();
    assert_eq!(b.append(v, "x"), Err(Error::Limit));
    assert_eq!(b.version(), v);
    assert_eq!(b.view().len_bytes(), MAX_BYTES);
    drop(b);
    assert!(matches!(
        TextBuffer::from_reader(io::repeat(b'x').take(MAX_BYTES as u64 + 1)),
        Err(Error::Limit)
    ));
    Ok(())
}
#[test]
#[ignore = "requires pinned local Unicode 18 GraphemeBreakTest data"]
fn uax29() -> Result<(), Box<dyn std::error::Error>> {
    let cases = std::fs::read_to_string(std::env::var("AXIOM_GRAPHEME_TEST")?)?;
    assert!(cases.starts_with("# GraphemeBreakTest-18.0.0.txt"));
    let mut count = 0;
    for (row, record) in cases.lines().enumerate() {
        let rule = record.split('#').next().unwrap_or("").trim();
        if rule.is_empty() {
            continue;
        }
        count += 1;
        for n in [0, 974, 978, 980, 982, 983] {
            let mut s = "x".repeat(n);
            s.push('\n');
            let mut edges = Vec::new();
            for item in rule.split_whitespace() {
                match item {
                    "÷" => edges.push(s.len()),
                    "×" => {}
                    code => s.push(char::try_from(u32::from_str_radix(code, 16)?)?),
                }
            }
            let b = TextBuffer::from_text(&s)?;
            let v = b.view();
            for w in edges.windows(2) {
                assert_eq!(
                    v.next_grapheme(Byte(w[0]))?.map(|v| v.byte()),
                    Some(Byte(w[1])),
                    "forward line {} prefix {n}",
                    row + 1
                );
                assert_eq!(
                    v.previous_grapheme(Byte(w[1]))?.map(|v| v.byte()),
                    Some(Byte(w[0])),
                    "reverse line {} prefix {n}",
                    row + 1
                );
            }
            for (i, _) in s.char_indices().skip(n + 1) {
                if v.check(Byte(i)).is_ok() {
                    assert_eq!(
                        v.boundary(Byte(i))?.is_some(),
                        edges.contains(&i),
                        "line {} prefix {n}",
                        row + 1
                    );
                }
            }
        }
    }
    assert_eq!(count, 853);
    println!("{count} cases");
    Ok(())
}
