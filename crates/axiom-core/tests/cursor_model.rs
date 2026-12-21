//! Flat differential oracle shared with the isolated libFuzzer binary.
use axiom_core::{
    cursor::{Direction::*, *},
    *,
};
use proptest::{
    prelude::*,
    test_runner::{Config, RngSeed},
};
use ropey as _;
use unicode_segmentation::UnicodeSegmentation;

const TOKENS: &[&str] = &[
    "", "x", "Қ", "日", "ب", "\r", "\n", "\r\n", "👩", "\u{301}", "\u{200d}", "💻", "🇰", "🇿",
    "e\u{301}",
];

fn edges(text: &str) -> Vec<usize> {
    text.grapheme_indices(true)
        .map(|(i, _)| i)
        .chain([text.len()])
        .collect()
}
fn right(text: &str, pos: usize) -> usize {
    text.grapheme_indices(true)
        .map(|(i, _)| i)
        .find(|&i| i >= pos)
        .unwrap_or(text.len())
}

// Pairwise set union until fixed point, independent of production sort/scan.
fn union(mut spans: Vec<(usize, usize)>) -> Vec<(usize, usize)> {
    'again: loop {
        for i in 0..spans.len() {
            for j in i + 1..spans.len() {
                let ((a, b), (c, d)) = (spans[i], spans[j]);
                if a == c || (a < d && c < b) {
                    spans[i] = (a.min(c), b.max(d));
                    spans.swap_remove(j);
                    continue 'again;
                }
            }
        }
        break;
    }
    spans.sort_unstable();
    spans
}
fn ranges(view: &SelectionSet) -> Vec<(usize, usize)> {
    view.cursors()
        .iter()
        .map(|c| {
            let r = c.selection.range();
            (r.start.0, r.end.0)
        })
        .collect()
}

pub(crate) fn scenario(bytes: &[u8]) -> Result<(), TestCaseError> {
    let mut text = String::from("a🦀\r\nҚ👩🏽‍💻!🇰🇿");
    for &b in bytes.iter().take(12) {
        text.push_str(TOKENS[b as usize % TOKENS.len()]);
    }
    let mut buf = TextBuffer::from_text(&text)?;
    let mut view = SelectionSet::new(buf.view(), Byte(0))?;
    for policy in [
        WordPolicy::Natural,
        WordPolicy::Identifier("_"),
        WordPolicy::Subword("_-"),
    ] {
        let mut v = view.clone();
        while v.primary().selection.head.byte < buf.view().end() {
            let start = v.primary().selection.head.byte;
            v.move_by(buf.view(), Motion::Word(Forward, policy), 1, false)?;
            let end = v.primary().selection.head.byte;
            prop_assert!(end > start && edges(&text).contains(&end.0));
            let mut back = v.clone();
            back.move_by(buf.view(), Motion::Word(Backward, policy), 1, false)?;
            prop_assert_eq!(back.primary().selection.head.byte, start);
        }
    }
    for block in bytes.chunks(12).take(16) {
        let previous = buf.snapshot();
        let old = text.clone();
        let pts = edges(&old);
        let pick = |i: u8| pts[i as usize % pts.len()];
        let mut proposed = Vec::new();
        let mut flat = Vec::new();
        for pair in block.chunks(2) {
            let a = pick(pair[0]);
            let b = pick(*pair.get(1).unwrap_or(&pair[0]));
            proposed.push(Selection::new(Byte(a), Byte(b)));
            flat.push((a.min(b), a.max(b)));
        }
        let primary = block[0] as usize % proposed.len();
        view.replace(&previous, &proposed, primary)?;
        let expected = union(flat);
        prop_assert_eq!(ranges(&view), expected.clone());
        let preferred = proposed[primary];
        let primary_range = view.primary().selection.range();
        prop_assert!(primary_range.start <= preferred.anchor.byte.min(preferred.head.byte));
        prop_assert!(primary_range.end >= preferred.anchor.byte.max(preferred.head.byte));
        prop_assert_eq!(view.primary().selection.backward(), preferred.backward());
        let original = view.clone();
        view.normalize();
        view.reverse();
        view.reverse();
        prop_assert_eq!(&view, &original);
        let bad = Byte(usize::MAX - block[0] as usize);
        prop_assert!(
            view.replace(&previous, &[Selection::caret(bad)], 0)
                .is_err()
        );
        prop_assert_eq!(&view, &original);

        // Compare the planned edits with forward assembly in the flat model.
        let payloads: Vec<_> = block
            .iter()
            .cycle()
            .take(expected.len())
            .map(|i| TOKENS[*i as usize % TOKENS.len()])
            .collect();
        let plan = view.plan(&previous, Action::Each(&payloads))?;
        let mut ends = Vec::new();
        let mut consumed = 0;
        text.clear();
        let mut planned = plan.edits().iter();
        for (&(a, b), &value) in expected.iter().zip(&payloads) {
            text.push_str(&old[consumed..a]);
            text.push_str(value);
            ends.push(text.len());
            consumed = b;
            if a != b || !value.is_empty() {
                let edit = planned
                    .next()
                    .ok_or(TestCaseError::fail("missing proposal"))?;
                prop_assert_eq!(edit.range.clone(), Byte(a)..Byte(b));
                prop_assert_eq!(edit.text, value);
            }
        }
        prop_assert!(planned.next().is_none());
        text.push_str(&old[consumed..]);
        let delta = plan.apply(&mut buf, &mut view)?;
        prop_assert_eq!(
            delta.after().revision(),
            previous.version().revision() + u64::from(text != old)
        );
        prop_assert!(previous.chunks().flat_map(str::bytes).eq(old.bytes()));
        prop_assert!(buf.view().chunks().flat_map(str::bytes).eq(text.bytes()));
        let carets = union(
            ends.into_iter()
                .map(|p| {
                    let n = right(&text, p);
                    (n, n)
                })
                .collect(),
        );
        prop_assert_eq!(ranges(&view), carets.clone());

        let forward = block[0] % 2 == 0;
        let new_edges = edges(&text);
        let mut moved = Vec::new();
        for &(p, _) in &carets {
            let i = new_edges
                .binary_search(&p)
                .map_err(|_| TestCaseError::fail("split cluster"))?;
            let dest = if forward {
                new_edges[(i + 1).min(new_edges.len() - 1)]
            } else {
                new_edges[i.saturating_sub(1)]
            };
            moved.push((dest, dest));
        }
        view.move_by(
            buf.view(),
            Motion::Grapheme(if forward { Forward } else { Backward }),
            1,
            false,
        )?;
        let moved = union(moved);
        prop_assert_eq!(ranges(&view), moved.clone());

        // Independently project right-biased carets through an external replacement.
        let snap = buf.snapshot();
        let stale = view.plan(&snap, Action::Replace("stale"))?;
        let base = view.clone();
        let a = new_edges[block[0] as usize % new_edges.len()];
        let b = new_edges[block[block.len() - 1] as usize % new_edges.len()];
        let (l, r) = (a.min(b), a.max(b));
        let token = TOKENS[block[0] as usize % TOKENS.len()];
        let changed = &text[l..r] != token;
        let c = buf.replace(snap.version(), Byte(l)..Byte(r), token)?;
        text.replace_range(l..r, token);
        if changed {
            let version = buf.version();
            prop_assert!(stale.apply(&mut buf, &mut view).is_err());
            prop_assert_eq!(version, buf.version());
            prop_assert_eq!(&base, &view);
        }
        view.remap(&snap, buf.view(), &c)?;
        let projected = union(
            moved
                .into_iter()
                .map(|(p, _)| {
                    let dest = if !changed || p < l {
                        p
                    } else {
                        l + token.len() + p.saturating_sub(r)
                    };
                    let n = right(&text, dest);
                    (n, n)
                })
                .collect(),
        );
        prop_assert_eq!(ranges(&view), projected);
        prop_assert_eq!(view.version(), buf.version());
        prop_assert!(buf.view().chunks().flat_map(str::bytes).eq(text.bytes()));
    }
    Ok(())
}

proptest! {
    #![proptest_config(Config{ cases:256, rng_seed:RngSeed::Fixed(6006), ..Config::default() })]
    #[test]
    fn histories(data in prop::collection::vec(any::<u8>(),1..100)) {
        scenario(&data)?;
    }
    #[test]
    fn inverse_motion(text in ".{0,70}", offset in any::<usize>()) {
        let b=TextBuffer::from_text(&text)?;
        let pts=edges(&text);
        let p=pts[offset%pts.len()];
        let mut v=SelectionSet::new(b.view(),Byte(p))?;
        let old=v.clone();
        if p<text.len() {
            v.move_by(b.view(),Motion::Grapheme(Forward),1,false)?;
            v.move_by(b.view(),Motion::Grapheme(Backward),1,false)?;
            prop_assert_eq!(v,old);
        }
    }
}

#[test]
#[ignore = "opt-in extreme collection and aggregate payload rejection"]
fn extreme() -> Result<(), Error> {
    let mut b = TextBuffer::from_text(&"a".repeat(MAX_EDITS))?;
    let input: Vec<_> = (0..=MAX_EDITS).map(|i| Selection::caret(Byte(i))).collect();
    assert!(matches!(
        SelectionSet::from_selections(b.view(), &input, 0, MAX_EDITS),
        Err(Error::Limit)
    ));
    let mut v = SelectionSet::from_selections(b.view(), &input[..MAX_EDITS], 0, MAX_EDITS)?;
    let before = v.clone();
    let stamp = b.version();
    assert!(matches!(
        v.plan(b.view(), Action::Replace(&"x".repeat(2049))),
        Err(Error::Limit)
    ));
    assert_eq!(v, before);
    assert_eq!(b.version(), stamp);
    v.plan(b.view(), Action::Erase(Forward))?
        .apply(&mut b, &mut v)?;
    assert_eq!(v.cursors().len(), 1);
    assert!(b.view().is_empty());
    Ok(())
}

#[test]
#[ignore = "opt-in bounded cursor fuzz campaign"]
fn fuzz_cursor() {
    use proptest::test_runner::TestRunner;
    let mut runner = TestRunner::new(Config {
        cases: 10000,
        rng_seed: RngSeed::Fixed(6060),
        failure_persistence: None,
        ..Config::default()
    });
    if let Err(e) = runner.run(&prop::collection::vec(any::<u8>(), 1..193), |bytes| {
        scenario(&bytes)
    }) {
        panic!("seed 6060: {e}")
    }
}
