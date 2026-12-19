//! Independent flat oracle and shrinking input-driven fuzz targets.
use axiom_core::{Affinity, Byte, Edit, Line, Scalar, Snapshot, TextBuffer, Utf16};
use proptest::{
    prelude::*,
    test_runner::{Config, RngSeed},
};
use ropey as _; // Per-test dependency lint on Rust 1.85. The oracle uses only String.
use unicode_segmentation::UnicodeSegmentation;

const TOKENS: &[&str] = &[
    "",
    "a",
    "🇰🇿",
    "👩🏽‍💻",
    "\r",
    "\n",
    "\r\n",
    "ب",
    "한",
    "中",
    "Қ",
    "\u{301}",
    "\0",
    "\u{200d}",
    "日",
];
fn valid(s: &str, i: usize) -> bool {
    s.is_char_boundary(i) && !(s[..i].ends_with('\r') && s[i..].starts_with('\n'))
}
fn points(s: &str) -> Vec<usize> {
    (0..=s.len()).filter(|&i| valid(s, i)).collect()
}
fn verify(s: &str, view: &Snapshot, at: usize) -> Result<(), TestCaseError> {
    prop_assert!(view.chunks().flat_map(str::bytes).eq(s.bytes()));
    prop_assert_eq!(view.len_bytes(), s.len());
    prop_assert_eq!(view.line_count(), s.matches('\n').count() + 1);
    let b = Byte(at);
    let prefix = &s[..at];
    let u = Utf16(prefix.encode_utf16().count());
    let scalar = Scalar(prefix.chars().count());
    prop_assert_eq!(view.from_utf16(u), Ok(b));
    prop_assert_eq!(view.from_scalar(scalar), Ok(b));
    prop_assert_eq!(view.scalar(b), Ok(scalar));
    prop_assert_eq!(view.utf16(b), Ok(u));
    let p = view.utf16_position(b)?;
    prop_assert_eq!(p.line, Line(prefix.matches('\n').count()));
    prop_assert_eq!(
        p.column.0,
        prefix
            .rsplit('\n')
            .next()
            .unwrap_or("")
            .encode_utf16()
            .count()
    );
    prop_assert_eq!(view.from_utf16_position(p), Ok(b));
    Ok(())
}
pub(crate) fn history(ops: &[[u8; 6]]) -> Result<(), TestCaseError> {
    let mut text = String::from("a😀\r\nҚب");
    let mut b = TextBuffer::from_text(&text)?;
    let first = b.snapshot();
    let mut revision = 0;
    let mut held = Vec::new();
    for &[mode, a, z, t, m, u] in ops {
        let prev = b.snapshot();
        let old = text.clone();
        let v = prev.version();
        let pts = points(&old);
        let pick = |n: u8| pts[usize::from(n) % pts.len()];
        let (x, y) = (pick(a), pick(z));
        let (l, r) = (x.min(y), x.max(y));
        let token = TOKENS[usize::from(t) % TOKENS.len()];
        let mut edits = vec![Edit {
            range: Byte(l)..Byte(r),
            text: token,
        }];
        match mode % 8 {
            0 => edits[0].range = Byte(x)..Byte(x),
            1 => edits[0].text = "",
            2 => edits[0].range = Byte(a as usize)..Byte(z as usize),
            3 => edits.push(Edit {
                range: Byte(pick(m))..Byte(pick(u)),
                text: "z",
            }),
            4 => edits.push(Edit {
                range: Byte(r)..Byte(r),
                text: "\n",
            }),
            5 => {
                held.push((prev.clone(), old.clone()));
                edits.clear()
            }
            6 => edits[0].range = Byte(x)..Byte(usize::MAX),
            _ => {}
        }
        let expected = if mode % 17 == 0 { first.version() } else { v };
        let mut accepted = expected == v;
        // Build forward from disjoint original slices, never edit in-place.
        let mut plan = edits.clone();
        plan.sort_by_key(|e| e.range.start);
        let mut assembled = String::new();
        let mut used = 0;
        let mut last = None;
        for e in plan {
            let (a, z) = (e.range.start.0, e.range.end.0);
            if a > z || !valid(&old, a) || !valid(&old, z) {
                accepted = false;
                break;
            }
            if a == z && e.text.is_empty() {
                continue;
            }
            if a < used || Some(a) == last {
                accepted = false;
                break;
            }
            assembled.push_str(&old[used..a]);
            assembled.push_str(e.text);
            used = z;
            last = Some(a);
        }
        if accepted {
            assembled.push_str(&old[used..]);
            text = assembled;
        }
        if m % 2 == 0 {
            edits.reverse()
        }
        let result = b.apply_edits(expected, &edits);
        prop_assert_eq!(result.is_ok(), accepted);
        if let Ok(c) = result {
            prop_assert_eq!(c.before(), v);
            prop_assert_eq!(c.after(), b.version());
            prop_assert_eq!(c.changes().is_empty(), text == old);
            let mut replay = String::new();
            let mut start = 0;
            for (idx, change) in c.changes().iter().enumerate() {
                for (s, span, rows) in [
                    (&old, &change.old, &change.old_lines),
                    (&text, &change.new, &change.new_lines),
                ] {
                    let row = |at: Byte| s[..at.0].matches('\n').count();
                    prop_assert_eq!(rows.clone(), Line(row(span.start))..Line(row(span.end) + 1));
                }
                replay.push_str(&old[start..change.old.start.0]);
                prop_assert_eq!(replay.len(), change.new.start.0);
                let inserted = c
                    .inserted(b.view(), idx)?
                    .ok_or(TestCaseError::fail("missing delta"))?;
                for part in inserted.chunks() {
                    replay.push_str(part);
                }
                prop_assert_eq!(replay.len(), change.new.end.0);
                start = change.old.end.0;
            }
            replay.push_str(&old[start..]);
            prop_assert_eq!(&replay, &text);
            for bias in [Affinity::Left, Affinity::Right] {
                let mut last = 0;
                for &p in &pts {
                    let mapped = c.map(&prev, b.view(), Byte(p), bias)?.0;
                    prop_assert!(mapped >= last && valid(&text, mapped));
                    last = mapped;
                }
            }
        }
        revision += u64::from(text != old);
        prop_assert_eq!(b.version().revision(), revision);
        prop_assert!(prev.chunks().flat_map(str::bytes).eq(old.bytes()));
        let positions = points(&text);
        verify(&text, b.view(), positions[u as usize % positions.len()])?;
    }
    for (s, old) in held {
        verify(&old, &s, old.len())?;
    }
    Ok(())
}
fn config() -> Config {
    Config {
        cases: 256,
        rng_seed: RngSeed::Fixed(1901),
        ..Config::default()
    }
}
proptest! {
 #![proptest_config(config())]
 #[test]
 fn edits_match(ops in prop::collection::vec(any::<[u8;6]>(),1..50)){ history(&ops)?; }
 #[test]
 fn construction(bytes in prop::collection::vec(any::<u8>(),0..256)){
    let expected=std::str::from_utf8(&bytes);
    let loaded=TextBuffer::from_reader(&bytes[..]);
    prop_assert_eq!(expected.is_ok(),loaded.is_ok());
    prop_assert_eq!(expected.is_ok(),TextBuffer::from_bytes(&bytes).is_ok());
    if let (Ok(s),Ok(b))=(expected,loaded){verify(s,b.view(),s.len())?;}
 }
 #[test]
 fn reversible(s in ".{0,64}",payload in "[a-zA-Z漢😀]{1,32}",a in any::<usize>()){
    let mut b=TextBuffer::from_text(&s)?;
    let pts=points(&s); let start=pts[a%pts.len()];
    b.insert(b.version(),Byte(start),&payload)?;
    b.delete(b.version(),Byte(start)..Byte(start+payload.len()))?;
    verify(&s,b.view(),start)?;
 }
 #[test]
 fn chunk_edges(prefix in 920usize..1050,parts in prop::collection::vec(0usize..TOKENS.len(),20..80)){
    let text="x".repeat(prefix)+&parts.iter().map(|i|TOKENS[*i]).collect::<String>();
    let b=TextBuffer::from_text(&text)?;
    for (i,g) in text.grapheme_indices(true).skip(prefix.saturating_sub(1)){
        prop_assert_eq!(b.view().next_grapheme(Byte(i))?.map(|x|x.byte()),Some(Byte(i+g.len())));
        prop_assert_eq!(b.view().previous_grapheme(Byte(i+g.len()))?.map(|x|x.byte()),Some(Byte(i)));
    }
 }
}

#[test]
#[ignore = "bounded release fuzz campaign, separate from commit tests"]
fn fuzz_sequences() {
    use proptest::test_runner::TestRunner;
    let mut runner = TestRunner::new(Config {
        cases: 10000,
        rng_seed: RngSeed::Fixed(5005),
        failure_persistence: None,
        ..Config::default()
    });
    let input = prop::collection::vec(any::<[u8; 6]>(), 1..101);
    if let Err(failure) = runner.run(&input, |ops| {
        let bytes = ops.as_flattened();
        prop_assert_eq!(
            TextBuffer::from_reader(bytes).is_ok(),
            std::str::from_utf8(bytes).is_ok()
        );
        history(&ops)
    }) {
        panic!("seed 5005: {failure}")
    }
}
