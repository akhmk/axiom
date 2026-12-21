//! Component-only cursor timings using the buffer sampler and summary rules.
use crate::{buffer::Case, platform};
use axiom_core::{
    Byte, TextBuffer,
    cursor::{
        Action, Direction::Forward, Find, Motion, Occurrence, Selection, SelectionSet, WordPolicy,
    },
};
use std::{
    hint::black_box,
    io::{Error, Result},
    time::{Duration, Instant},
};

const MIB: usize = 1 << 20;
const ROW: &str = "getUserName Қ 👩🏽‍💻\r\n";
const MARK: &str = "marker_case";

fn check(ok: bool) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Error::other("cursor fixture mismatch"))
    }
}

fn run_count(b: &mut TextBuffer, text: &str, count: usize, end: Instant) -> Result<()> {
    let size = text.len();
    let label = format!("mixed_{count}");
    let case = Case {
        kind: &label,
        size,
        end,
    };
    let n = match count {
        1 => 1000,
        10000 => 10,
        _ => 100,
    };
    let stride = (size / ROW.len() - 1) / count * ROW.len();
    check(stride > 0)?;
    let starts: Vec<_> = (0..count)
        .map(|i| Selection::caret(Byte(i * stride)))
        .collect();
    let mut view =
        SelectionSet::from_selections(b.view(), &starts, 0, count).map_err(Error::other)?;
    let mut reversed = starts.clone();
    reversed.reverse();
    case.measure("normalize", n, count, |_| {
        let start = Instant::now();
        let v = SelectionSet::from_selections(b.view(), black_box(&reversed), count - 1, count)
            .map_err(Error::other)?;
        let t = start.elapsed();
        check(
            v.cursors()
                .iter()
                .map(|c| c.selection)
                .eq(starts.iter().copied())
                && v.primary().selection == starts[0],
        )?;
        Ok((t, v))
    })?;
    let mut emoji = view.clone();
    emoji
        .move_by(b.view(), Motion::Grapheme(Forward), 14, false)
        .map_err(Error::other)?;
    for (name, origin, motion, extend, offset) in [
        ("right", &view, Motion::Grapheme(Forward), false, 1),
        ("emoji", &emoji, Motion::Grapheme(Forward), false, 30),
        (
            "word",
            &view,
            Motion::Word(Forward, WordPolicy::Identifier("_")),
            false,
            11,
        ),
        (
            "subword",
            &view,
            Motion::Word(Forward, WordPolicy::Subword("_-")),
            false,
            3,
        ),
        ("down", &view, Motion::Vertical(Forward), false, ROW.len()),
        ("extend", &view, Motion::Line(Forward), true, 30),
    ] {
        case.measure(name, n, count, |_| {
            let mut v = origin.clone();
            let start = Instant::now();
            v.move_by(b.view(), motion, 1, extend)
                .map_err(Error::other)?;
            let t = start.elapsed();
            check(
                v.cursors().len() == count
                    && v.cursors().iter().enumerate().all(|(i, c)| {
                        let head = Byte(i * stride + offset);
                        c.selection.head.byte == head
                            && c.selection.anchor.byte
                                == if extend { Byte(i * stride) } else { head }
                    }),
            )?;
            Ok((t, v))
        })?;
    }
    case.measure("plan", n, count, |_| {
        let start = Instant::now();
        let plan = view
            .plan(b.view(), Action::Replace("!"))
            .map_err(Error::other)?;
        let t = start.elapsed();
        check(plan.edits().len() == count)?;
        Ok((t, plan))
    })?;
    for name in ["insert", "remap", "delete"] {
        case.measure(name, n, count, |_| {
            let old = b.snapshot();
            let mut reader = view.clone();
            let insert = view
                .plan(&old, Action::Replace("!"))
                .map_err(Error::other)?;
            let start = Instant::now();
            let change = insert.apply(b, &mut view).map_err(Error::other)?;
            let insertion = start.elapsed();
            check(change.changes().len() == count && b.view().len_bytes() == size + count)?;
            let start = Instant::now();
            reader
                .remap(&old, b.view(), &change)
                .map_err(Error::other)?;
            let mapping = start.elapsed();
            check(
                reader == view
                    && view
                        .cursors()
                        .iter()
                        .enumerate()
                        .all(|(i, c)| c.selection == Selection::caret(Byte(i * (stride + 1) + 1))),
            )?;
            let delete = view
                .plan(
                    b.view(),
                    Action::Erase(axiom_core::cursor::Direction::Backward),
                )
                .map_err(Error::other)?;
            let start = Instant::now();
            let delta = delete.apply(b, &mut view).map_err(Error::other)?;
            let deletion = start.elapsed();
            check(
                delta.changes().len() == count
                    && view
                        .cursors()
                        .iter()
                        .map(|c| c.selection)
                        .eq(starts.iter().copied()),
            )?;
            let t = match name {
                "insert" => insertion,
                "remap" => mapping,
                _ => deletion,
            };
            Ok((t, ()))
        })?;
    }
    check(b.view().chunks().flat_map(str::bytes).eq(text.bytes()))
}

pub(crate) fn run(mode: &str) -> Result<()> {
    let end = Instant::now() + Duration::from_secs(240);
    println!(
        "AXIOM-CURSOR\t1\t{mode}\tmixed32\t{}\t{}\t{}\t{}\t{}",
        env!("BUILD_TARGET"),
        env!("BUILD_RUSTC"),
        env!("PROFILE_NAME"),
        env!("BUILD_REV"),
        env!("TREE")
    );
    println!("environment\t{:?}", platform::metadata());
    check(ROW.len() == 32)?;
    let sizes: &[usize] = match mode {
        "smoke" => &[10240],
        "stress" => &[100 * MIB],
        _ => &[10240, 102400, MIB, 10 * MIB],
    };
    for &size in sizes {
        let mut text = ROW.repeat(size / ROW.len());
        let marker = size - ROW.len();
        text.replace_range(marker..marker + MARK.len(), MARK);
        let mut b = TextBuffer::from_text(&text).map_err(Error::other)?;
        let case = Case {
            kind: "mixed_1",
            size,
            end,
        };
        let scans = if size <= 102400 {
            100
        } else if size <= MIB {
            10
        } else {
            3
        };
        case.measure("occurrences", scans, size, |_| {
            let mut v = SelectionSet::new(b.view(), Byte(0)).map_err(Error::other)?;
            let start = Instant::now();
            let found = v
                .occurrences(b.view(), MARK, Find::default(), Occurrence::All)
                .map_err(Error::other)?;
            let t = start.elapsed();
            check(
                found
                    && v.cursors().len() == 1
                    && v.primary().selection.range() == (Byte(marker)..Byte(marker + MARK.len())),
            )?;
            Ok((t, v))
        })?;
        let counts: &[usize] = match mode {
            "smoke" => &[1, 10],
            "stress" => &[1, 10, 100, 1000, 10000],
            _ => &[1, 10, 100, 1000],
        };
        for &count in counts {
            if count < size / ROW.len() {
                run_count(&mut b, &text, count, end)?;
            }
        }
    }
    println!("status\tpassed");
    Ok(())
}
