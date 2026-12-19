//! Headless interaction contracts. No display, command registry or file effects.
use axiom_core::{
    cursor::{Direction::*, *},
    *,
};
use unicode_segmentation::UnicodeSegmentation;
use {proptest as _, ropey as _};

const IDENT: WordPolicy<'static> = WordPolicy::Identifier("_");
const PART: WordPolicy<'static> = WordPolicy::Subword("_-");
fn at(v: &SelectionSet) -> Byte {
    v.primary().selection.head.byte
}
fn heads(v: &SelectionSet) -> Vec<usize> {
    v.cursors()
        .iter()
        .map(|c| c.selection.head.byte.0)
        .collect()
}
fn sel(a: usize, b: usize) -> Selection {
    Selection::new(Byte(a), Byte(b))
}
fn pos(line: usize, col: usize) -> Position<Scalar> {
    Position {
        line: Line(line),
        column: Scalar(col),
    }
}

#[test]
fn grapheme_roundtrip_and_crossing_anchor() -> Result<(), Error> {
    for text in [
        "",
        "x",
        "Қазақ العربية 中日本語 русский e\u{301}👩🏽‍💻🇰🇿\r\n🦀",
        &format!("x{}z", "\u{301}".repeat(2500)),
    ] {
        let b = TextBuffer::from_text(text)?;
        let s = b.view();
        let mut v = SelectionSet::new(s, Byte(0))?;
        for (i, g) in text.grapheme_indices(true) {
            assert_eq!(at(&v), Byte(i));
            v.move_by(s, Motion::Grapheme(Forward), 1, true)?;
            assert_eq!(v.primary().selection.anchor.byte, Byte(0));
            assert_eq!(at(&v), Byte(i + g.len()));
        }
        v.move_by(s, Motion::Grapheme(Forward), 1, false)?;
        assert_eq!(at(&v), s.end());
        for (i, _) in text.grapheme_indices(true).rev() {
            v.move_by(s, Motion::Grapheme(Backward), 1, false)?;
            assert_eq!(at(&v), Byte(i));
        }
        v.select_all(s)?;
        assert_eq!(v.primary().selection.range(), Byte(0)..s.end());
    }
    let b = TextBuffer::from_text("abc")?;
    let s = b.view();
    let mut v = SelectionSet::new(s, Byte(1))?;
    v.move_by(s, Motion::Document(Forward), 1, true)?;
    let anchor = v.primary().selection.anchor;
    v.move_by(s, Motion::Grapheme(Backward), 3, true)?;
    assert_eq!(v.primary().selection.anchor, anchor);
    assert!(v.primary().selection.backward());
    for (how, dest) in [
        (Collapse::Anchor, 1),
        (Collapse::Head, 0),
        (Collapse::Start, 0),
        (Collapse::End, 1),
    ] {
        let mut copy = v.clone();
        copy.collapse(how);
        assert_eq!(at(&copy), Byte(dest));
        assert!(copy.primary().selection.range().is_empty());
    }
    Ok(())
}

#[test]
fn scalar_goals_tabs_clipping_lines_and_columns() -> Result<(), Error> {
    let b = TextBuffer::from_text("\t語😀x\r\nz\n\nabce\u{301}X\n  foo \t\n  \nend")?;
    let s = b.view();
    let mut v = SelectionSet::new(s, Byte(0))?;
    v.move_by(s, Motion::Line(Forward), 1, false)?;
    for (line, col) in [(1, 1), (2, 0), (3, 3), (4, 4)] {
        v.move_by(s, Motion::Vertical(Forward), 1, true)?;
        assert_eq!(s.scalar_position(at(&v))?, pos(line, col));
        assert_eq!(v.primary().preferred, Some(Scalar(4)));
    }
    v.move_by(s, Motion::NonBlank(Backward), 1, false)?;
    assert_eq!(s.scalar_position(at(&v))?, pos(4, 2));
    assert_eq!(v.primary().preferred, None);
    v.move_by(s, Motion::NonBlank(Forward), 1, true)?;
    assert_eq!(s.slice(v.primary().selection.range())?.to_string(), "foo");
    v.move_by(s, Motion::To(pos(5, 0)), 1, false)?;
    v.move_by(s, Motion::NonBlank(Backward), 1, false)?;
    assert_eq!(s.scalar_position(at(&v))?, pos(5, 2));
    v.move_by(s, Motion::Vertical(Forward), 20, false)?;
    assert_eq!(s.scalar_position(at(&v))?, pos(6, 2));
    v.move_by(s, Motion::Vertical(Backward), 20, false)?;
    assert_eq!(s.scalar_position(at(&v))?, pos(0, 2));
    v.select_lines(s)?;
    assert_eq!(
        s.slice(v.primary().selection.range())?.to_string(),
        "\t語😀x\r\n"
    );
    v.columns(s, pos(3, 4), pos(0, 0))?;
    assert_eq!(v.cursors().len(), 4);
    assert_eq!(v.primary().selection, sel(9, 0));
    assert_eq!(
        s.slice(v.cursors()[3].selection.range())?.to_string(),
        "abc"
    );
    Ok(())
}

#[test]
fn word_run_crosses_chunks_and_stops_before_crlf() -> Result<(), Error> {
    let token = "x".repeat(2048) + "A\u{301}Я";
    let b = TextBuffer::from_text(&(token.clone() + "\r\nmore"))?;
    let mut v = SelectionSet::new(b.view(), Byte(0))?;
    v.move_by(b.view(), Motion::Word(Forward, IDENT), 1, false)?;
    assert_eq!(at(&v), Byte(token.len()));
    v.move_by(b.view(), Motion::Word(Forward, IDENT), 1, false)?;
    assert_eq!(at(&v), Byte(token.len() + 2));
    v.move_by(b.view(), Motion::Word(Backward, IDENT), 2, false)?;
    assert_eq!(at(&v), Byte(0));
    Ok(())
}

#[test]
fn policies_and_subword_symmetry() -> Result<(), Error> {
    for (text, policy, parts) in [
        ("getUserName", PART, vec!["get", "User", "Name"]),
        (
            "HTTPRequestHandler",
            PART,
            vec!["HTTP", "Request", "Handler"],
        ),
        (
            "user_profile_id",
            PART,
            vec!["user", "_", "profile", "_", "id"],
        ),
        ("parseJSONResponse", PART, vec!["parse", "JSON", "Response"]),
        ("version2Config", PART, vec!["version", "2", "Config"]),
        (
            "kebab-case",
            WordPolicy::Identifier("_-"),
            vec!["kebab-case"],
        ),
        ("snake_case", IDENT, vec!["snake_case"]),
        (
            "don’t go...😀",
            WordPolicy::Natural,
            vec!["don’t", " ", "go", "...", "😀"],
        ),
        ("Қазақ_لغة42", IDENT, vec!["Қазақ_لغة42"]),
        ("a::漢字", WordPolicy::Subword(":"), vec!["a", "::", "漢字"]),
    ] {
        let b = TextBuffer::from_text(text)?;
        let s = b.view();
        let mut v = SelectionSet::new(s, Byte(0))?;
        for part in &parts {
            let old = at(&v);
            v.move_by(s, Motion::Word(Forward, policy), 1, true)?;
            assert_eq!(s.slice(old..at(&v))?.to_string(), *part);
        }
        for part in parts.iter().rev() {
            let old = at(&v);
            v.move_by(s, Motion::Word(Backward, policy), 1, false)?;
            assert_eq!(s.slice(at(&v)..old)?.to_string(), *part);
        }
    }
    let mut b = TextBuffer::from_text("foo_bar baz")?;
    let mut v = SelectionSet::new(b.view(), Byte(2))?;
    v.move_by(b.view(), Motion::WordStart(IDENT), 1, false)?;
    assert_eq!(at(&v), Byte(0));
    v.move_by(b.view(), Motion::WordEnd(IDENT), 1, false)?;
    assert_eq!(at(&v), Byte(7));
    v.plan(b.view(), Action::EraseWord(Backward, IDENT))?
        .apply(&mut b, &mut v)?;
    v.plan(b.view(), Action::EraseWord(Forward, IDENT))?
        .apply(&mut b, &mut v)?;
    v.select_word(b.view(), IDENT)?;
    assert_eq!(v.primary().selection.range(), Byte(0)..Byte(3));
    assert_eq!(b.view().chunks().collect::<String>(), "baz");
    Ok(())
}

#[test]
fn normalization_and_primary_survival() -> Result<(), Error> {
    let b = TextBuffer::from_text("0123456789")?;
    let s = b.view();
    let mut v = SelectionSet::new(s, Byte(0))?;
    v.replace(
        s,
        &[
            sel(7, 7),
            sel(1, 3),
            sel(5, 2),
            sel(4, 6),
            sel(3, 3),
            sel(6, 7),
            sel(7, 7),
        ],
        2,
    )?;
    let primary = v.primary();
    assert_eq!(primary.selection, sel(6, 1));
    assert_eq!(heads(&v), vec![1, 7, 7]);
    v.add(s, sel(2, 3))?;
    assert_eq!(v.primary(), primary);
    let copy = v.clone();
    v.normalize();
    v.reverse();
    v.reverse();
    assert_eq!(copy, v);
    v.set_primary(v.cursors()[2].id)?;
    v.remove(v.primary().id)?;
    assert_eq!(v.primary().selection, sel(6, 7));
    v.clear_secondary();
    assert_eq!(v.remove_latest(), Err(Error::InvalidSelection));
    Ok(())
}

#[test]
fn literal_search_limits_edges_and_wrap() -> Result<(), Error> {
    let b = TextBuffer::from_text("One one stone ONE")?;
    let s = b.view();
    let opts = Find {
        whole_word: Some(IDENT),
        ascii_insensitive: true,
        wrap: true,
    };
    let mut v = SelectionSet::new(s, Byte(0))?;
    assert!(v.occurrences(s, "one", opts, Occurrence::Add(Forward))?);
    assert_eq!(v.primary().selection.range(), Byte(0)..Byte(3));
    v.occurrences(s, "one", opts, Occurrence::Add(Backward))?;
    assert_eq!(heads(&v), vec![3, 17]);
    v.occurrences(s, "one", opts, Occurrence::Skip(Forward))?;
    assert_eq!(heads(&v), vec![3, 7]);
    v.remove_latest()?;
    assert_eq!(heads(&v), vec![3]);
    v.occurrences(s, "one", opts, Occurrence::All)?;
    assert_eq!(heads(&v), vec![3, 7, 17]);
    assert!(!v.occurrences(s, "one", opts, Occurrence::Add(Forward))?);
    let mut limited = SelectionSet::from_selections(s, &[sel(0, 0)], 0, 2)?;
    let before = limited.clone();
    assert_eq!(
        limited.occurrences(s, "one", opts, Occurrence::All),
        Err(Error::Limit)
    );
    assert_eq!(
        limited.occurrences(s, "", opts, Occurrence::All),
        Err(Error::EmptyPattern)
    );
    assert_eq!(limited, before);
    for (text, literal, ends) in [
        ("aaaaa", "aa", vec![2, 4]),
        ("ee\u{301}e", "e", vec![1, 5]),
        ("\r\n\n", "\n", vec![3]),
        ("ҚқҚ", "Қ", vec![2, 6]),
        ("aababa", "aba", vec![4]),
    ] {
        let b = TextBuffer::from_text(text)?;
        let mut v = SelectionSet::new(b.view(), Byte(0))?;
        v.occurrences(b.view(), literal, Find::default(), Occurrence::All)?;
        assert_eq!(heads(&v), ends);
    }
    let text = "a".repeat(980) + "needle跨界";
    let b = TextBuffer::from_text(&text)?;
    let mut v = SelectionSet::new(b.view(), Byte(0))?;
    assert!(v.occurrences(b.view(), "needle跨界", Find::default(), Occurrence::All)?);
    assert_eq!(at(&v), b.view().end());
    Ok(())
}

#[test]
fn atomic_replacements_and_shared_edges() -> Result<(), Error> {
    let mut b = TextBuffer::from_text("abcd")?;
    let mut v = SelectionSet::from_selections(b.view(), &[sel(2, 0), sel(2, 3), sel(3, 3)], 1, 10)?;
    let old = b.snapshot();
    let plan = v.plan(&old, Action::Each(&["甲", "XY", "!"]))?;
    assert_eq!(plan.before(), &v);
    assert_eq!(plan.edits().len(), 3);
    let changes = plan.apply(&mut b, &mut v)?;
    assert_eq!(changes.after().revision(), 1);
    assert_eq!(b.view().chunks().collect::<String>(), "甲XY!d");
    assert_eq!(heads(&v), vec![3, 5, 6]);
    assert_eq!(at(&v), Byte(5));
    assert_eq!(old.chunks().collect::<String>(), "abcd");
    v.plan(b.view(), Action::Erase(Backward))?
        .apply(&mut b, &mut v)?;
    assert_eq!(b.view().chunks().collect::<String>(), "Xd");
    assert_eq!(heads(&v), vec![0, 1]);
    v.plan(b.view(), Action::Erase(Forward))?
        .apply(&mut b, &mut v)?;
    assert!(b.view().is_empty());
    assert_eq!(heads(&v), vec![0]);
    Ok(())
}

#[test]
fn merged_word_deletions_and_cluster_joins() -> Result<(), Error> {
    let mut b = TextBuffer::from_text("abcdef!")?;
    let mut v = SelectionSet::from_selections(b.view(), &[sel(2, 2), sel(4, 4)], 1, 8)?;
    let plan = v.plan(b.view(), Action::EraseWord(Forward, IDENT))?;
    assert_eq!(plan.edits().len(), 1);
    plan.apply(&mut b, &mut v)?;
    assert_eq!(b.view().chunks().collect::<String>(), "ab!");
    assert_eq!(heads(&v), vec![2]);
    for (text, a, z, expected, where_to) in
        [("a\rX\n", 2, 3, "a\r\n", 3), ("👩X💻", 4, 5, "👩‍💻", 11)]
    {
        let mut b = TextBuffer::from_text(text)?;
        let mut v = SelectionSet::from_selections(b.view(), &[sel(a, z)], 0, 1)?;
        let payload = if a == 2 { "" } else { "\u{200d}" };
        v.plan(b.view(), Action::Replace(payload))?
            .apply(&mut b, &mut v)?;
        assert_eq!(b.view().chunks().collect::<String>(), expected);
        assert_eq!(at(&v), Byte(where_to));
    }
    Ok(())
}

#[test]
fn other_views_affinity_and_stale_plans() -> Result<(), Error> {
    let mut b = TextBuffer::from_text("ab")?;
    let s = b.snapshot();
    let mut writer = SelectionSet::new(&s, Byte(1))?;
    let mut reader = writer.clone();
    let mut left = Selection::caret(Byte(1));
    left.head.affinity = Affinity::Left;
    left.anchor = left.head;
    let mut other = SelectionSet::from_selections(&s, &[left], 0, 1)?;
    let stale = reader.plan(&s, Action::Delete)?;
    let plan = writer.plan(&s, Action::Replace("\u{301}"))?;
    assert_eq!(plan.apply(&mut b, &mut other), Err(Error::StaleSelection));
    assert_eq!(b.version(), s.version());
    let c = writer
        .plan(&s, Action::Replace("\u{301}"))?
        .apply(&mut b, &mut writer)?;
    assert_eq!(at(&writer), Byte(3));
    assert!(matches!(
        stale.apply(&mut b, &mut reader),
        Err(Error::Stale(..))
    ));
    assert_eq!(reader.version(), s.version());
    assert!(reader.remap(&s, &s, &c).is_err());
    reader.remap(&s, b.view(), &c)?;
    other.remap(&s, b.view(), &c)?;
    assert_eq!(at(&reader), Byte(3));
    assert_eq!(at(&other), Byte(0));
    let old = b.snapshot();
    let c = b.replace(b.version(), Byte(0)..old.end(), "👍🏽")?;
    reader.remap(&old, b.view(), &c)?;
    other.remap(&old, b.view(), &c)?;
    assert_eq!(at(&reader), b.view().end());
    assert_eq!(at(&other), Byte(0));
    Ok(())
}

#[test]
fn malformed_requests_are_atomic() -> Result<(), Error> {
    let b = TextBuffer::from_text("e\u{301}\r\n🦀")?;
    let s = b.view();
    let mut v = SelectionSet::from_selections(s, &[sel(0, 0), sel(3, 3)], 1, 2)?;
    let before = v.clone();
    for bad in [1, 2, 4, usize::MAX] {
        assert!(v.replace(s, &[sel(0, 0), sel(0, bad)], 1).is_err());
    }
    assert!(v.plan(s, Action::Each(&["x"])).is_err());
    assert_eq!(v.add(s, sel(5, 5)), Err(Error::Limit));
    assert_eq!(
        v.move_by(s, Motion::To(pos(0, 1)), 1, false),
        Err(Error::SplitGrapheme(Byte(1)))
    );
    assert!(v.move_by(s, Motion::Line(Forward), 0, true).is_err());
    assert!(v.columns(s, pos(0, 0), pos(usize::MAX, 0)).is_err());
    let foreign = TextBuffer::new()?;
    assert!(
        v.move_with(s, true, |c| {
            let root = if c.selection.head.byte == Byte(0) {
                s
            } else {
                foreign.view()
            };
            root.boundary(Byte(0))?.ok_or(Error::Invariant)
        })
        .is_err()
    );
    assert!(
        v.move_by(foreign.view(), Motion::Document(Forward), 1, false)
            .is_err()
    );
    assert_eq!(v, before);
    Ok(())
}
