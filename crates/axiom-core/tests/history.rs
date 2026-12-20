//! Real session, buffer and cursor integration.
use axiom_core::{
    Byte, Edit, TextBuffer,
    command::{Access, Arg, Budget, Call, Failure, Registry, Source},
    cursor::{Selection, SelectionSet},
    history::*,
};
use {proptest as _, ropey as _, unicode_segmentation as _};
const A: ViewId = ViewId(1);
const B: ViewId = ViewId(2);
const KEY: Key = Key {
    workspace: 10,
    document: 20,
    history: 30,
};
const WRITE: Access = Access {
    read: true,
    write: true,
    interact: true,
    disabled: false,
    read_only: false,
};
fn setup<'a>(r: &'a Registry, text: &str) -> Result<Timeline<'a>> {
    let b = TextBuffer::from_text(text)?;
    let set = SelectionSet::new(b.view(), Byte(0))?;
    let mut t = Timeline::new(r, KEY, b, Limits::default())?;
    t.attach(A, set, WRITE)?;
    Ok(t)
}
fn input(t: &Timeline<'_>, v: ViewId, ms: u64) -> Result<Input> {
    Ok(Input {
        view: v,
        base: t.view(v)?.stamp(),
        source: Source::Keyboard,
        millis: ms,
    })
}
fn insert(text: &str) -> Call<'_> {
    Call {
        arg: Arg::Text(text),
        ..Call::new("editor.text.insert")
    }
}
fn value(t: &Timeline<'_>) -> String {
    t.snapshot().chunks().collect()
}
fn add(t: &mut Timeline<'_>, ms: u64, text: &str) -> Result<NodeId> {
    Ok(
        t.execute(input(t, A, ms)?, insert(text), &Budget::default())?
            .position,
    )
}
#[test]
fn alternatives_and_monotonic_publications() -> Result<()> {
    let r = Registry::with_history()?;
    let mut t = setup(&r, "")?;
    let budget = Budget::default();
    assert!(matches!(
        t.undo(input(&t, A, 0)?, &budget),
        Err(Fault::NoUndo)
    ));
    let b = add(&mut t, 0, "B")?;
    let c = add(&mut t, 900, "C")?;
    let old = t.snapshot().clone();
    t.undo(input(&t, A, 1)?, &budget)?;
    let d = add(&mut t, 901, "D")?;
    assert_eq!(t.children(b)?.collect::<Vec<_>>(), [c, d]);
    t.undo(input(&t, A, 2)?, &budget)?;
    assert_eq!(t.redo_target(), Some(d));
    t.redo_branch(input(&t, A, 3)?, c, &budget)?;
    assert_eq!(value(&t), "BC");
    let prior = t.snapshot().version();
    t.navigate(input(&t, A, 4)?, d, &budget)?;
    assert_eq!(value(&t), "BD");
    assert_eq!(old.chunks().collect::<String>(), "BC");
    assert!(prior.revision() < t.snapshot().version().revision());
    assert!(matches!(
        t.redo(input(&t, A, 5)?, &budget),
        Err(Fault::NoRedo)
    ));
    assert_eq!(t.prune(c), Err(Fault::Branch));
    t.prune(b)?;
    t.validate()?;
    assert_eq!(t.root(), b);
    t.clear_alternatives()?;
    assert_eq!(t.info(c).err(), Some(Fault::Unknown));
    t.clear();
    assert_eq!(t.groups(), 0);
    assert_eq!(value(&t), "BD");
    assert!(add(&mut t, 1, "x")? > d);
    t.validate()
}

#[test]
fn macro_prefix_is_reversible_and_coordinates_never_rebased() -> Result<()> {
    let r = Registry::with_history()?;
    let mut t = setup(&r, "")?;
    let m = axiom_core::command::Macro::import(&r, &[Call::new("editor.text.tab"); 3])?;
    let budget = Budget::default();
    let mut committed = 0;
    let result = t.play(input(&t, A, 0)?, &m, &budget, |_| {
        committed += 1;
        if committed == 2 {
            budget.cancel()
        }
    });
    assert_eq!(result, Err(Fault::Command(Failure::Cancelled)));
    assert_eq!(value(&t), "\t\t");
    assert_eq!(t.groups(), 1);
    let budget = Budget::default();
    t.undo(input(&t, A, 1)?, &budget)?;
    assert_eq!(value(&t), "");
    let mut group = t.begin(A, Source::Keyboard, None)?;
    group.append(2, insert("abc"), &budget)?;
    let absolute = Call {
        arg: Arg::At(Byte(1)),
        ..Call::new("editor.multicursor.add")
    };
    assert_eq!(
        group.append(3, absolute, &budget).err(),
        Some(Fault::Command(Failure::Stale))
    );
    group.finish();
    t.validate()
}
#[test]
fn typing_explicit_and_failure_boundaries() -> Result<()> {
    let r = Registry::with_history()?;
    let mut t = setup(&r, "")?;
    let budget = Budget::default();
    let first = add(&mut t, 0, "Ж")?;
    assert_eq!(add(&mut t, 100, "中")?, first);
    let split = add(&mut t, 120, " ")?;
    assert_ne!(first, split);
    let paste = add(&mut t, 130, "pasted")?;
    assert_ne!(paste, split);
    let mut g = t.begin(A, Source::Palette, Some(TransactionId(47)))?;
    g.append(135, insert("x"), &budget)?;
    g.append(136, Call::new("editor.text.tab"), &budget)?;
    assert!(g.append(137, Call::new("unknown.id"), &budget).is_err());
    assert!(matches!(
        g.append(138, insert("y"), &budget),
        Err(Fault::Group)
    ));
    let node = g.abort().ok_or(Fault::Unknown)?;
    assert_eq!(t.info(node)?.ok_or(Fault::Unknown)?.steps, 2);
    assert_eq!(value(&t), "Ж中 pastedx\t");
    t.undo(input(&t, A, 200)?, &budget)?;
    assert_eq!(value(&t), "Ж中 pasted");
    t.navigate(input(&t, A, 201)?, t.root(), &budget)?;
    assert_eq!(value(&t), "");
    t.redo(input(&t, A, 220)?, &budget)?;
    assert_eq!(value(&t), "Ж中");
    t.validate()
}
#[test]
fn canonical_inverse_and_complete_replacement() -> Result<()> {
    let r = Registry::with_history()?;
    let budget = Budget::default();
    for (before, after, edits) in [
        ("x\ry\n", "\r\n", vec![(0, 1, ""), (2, 3, "")]),
        ("abcdef", "abef", vec![(2, 3, ""), (3, 4, "")]),
        ("ab", "\r\n", vec![(0, 1, "\r"), (1, 2, "\n")]),
        ("a\r\n中", "👩🏽‍💻e\u{301}", vec![(0, 6, "👩🏽‍💻e\u{301}")]),
        ("ab\n", "a\r\n", vec![(1, 2, "\r")]),
        ("abc", "1b3", vec![(2, 3, "3"), (0, 1, "1")]),
    ] {
        let mut t = setup(&r, before)?;
        let ops: Vec<_> = edits
            .into_iter()
            .map(|(x, y, text)| Edit {
                range: Byte(x)..Byte(y),
                text,
            })
            .collect();
        t.batch(A, t.view(A)?.stamp(), 0, &ops, &budget)?;
        assert_eq!(value(&t), after);
        t.undo(input(&t, A, 0)?, &budget)?;
        assert_eq!(value(&t), before);
        t.redo(input(&t, A, 1)?, &budget)?;
        assert_eq!(value(&t), after);
        t.validate()?;
    }
    Ok(())
}
#[test]
fn adjacent_edits_that_cancel_do_not_create_unreplayable_steps() -> Result<()> {
    let r = Registry::with_history()?;
    let mut t = setup(&r, "abc")?;
    t.attach(B, SelectionSet::new(t.snapshot(), Byte(1))?, WRITE)?;
    let budget = Budget::default();
    let edits = [
        Edit {
            range: Byte(0)..Byte(1),
            text: "",
        },
        Edit {
            range: Byte(1)..Byte(2),
            text: "ab",
        },
        Edit {
            range: Byte(2)..Byte(3),
            text: "C",
        },
    ];
    let a = t.view(A)?.stamp();
    let b = t.view(B)?.stamp();
    assert!(t.batch(A, a, 0, &edits[..2], &budget)?.changes.is_empty());
    assert_eq!(t.groups(), 0);
    assert_eq!(t.view(A)?.stamp(), a);
    assert_eq!(t.view(B)?.stamp(), b);
    let result = t.batch(A, a, 1, &edits, &budget)?;
    assert_eq!(result.changes[0].changes().len(), 1);
    assert_eq!(value(&t), "abC");
    t.undo(input(&t, A, 2)?, &budget)?;
    assert_eq!(value(&t), "abc");
    t.redo(input(&t, A, 3)?, &budget)?;
    assert_eq!(value(&t), "abC");
    t.validate()
}

#[test]
fn shared_views_reverse_and_close() -> Result<()> {
    let r = Registry::with_history()?;
    let mut t = setup(&r, "abc def")?;
    let budget = Budget::default();
    let set = SelectionSet::from_selections(
        t.snapshot(),
        &[
            Selection::new(Byte(3), Byte(0)),
            Selection::new(Byte(7), Byte(4)),
        ],
        1,
        8,
    )?;
    t.attach(B, set.clone(), WRITE)?;
    t.execute(input(&t, B, 0)?, insert("Q"), &budget)?;
    assert_eq!(value(&t), "Q Q");
    let edited = t.view(B)?.view().clone();
    t.undo(input(&t, A, 1)?, &budget)?;
    assert_eq!(t.view(B)?.view().cursors(), set.cursors());
    assert_eq!(t.view(B)?.view().primary(), set.primary());
    assert_eq!(t.view(A)?.view().version(), t.snapshot().version());
    t.redo(input(&t, B, 2)?, &budget)?;
    assert_eq!(t.view(B)?.view().cursors(), edited.cursors());
    t.close(B)?;
    t.undo(input(&t, A, 4)?, &budget)?;
    assert_eq!(value(&t), "abc def");
    t.validate()
}
#[test]
fn denied_stale_cancelled_or_over_budget_preserves_state() -> Result<()> {
    let r = Registry::with_history()?;
    let mut t = setup(&r, "")?;
    let old = input(&t, A, 0)?;
    let budget = Budget::default();
    let x = add(&mut t, 1, "x")?;
    assert!(matches!(
        t.undo(old, &budget),
        Err(Fault::Command(Failure::Stale))
    ));
    t.restrict(A, "editor.history.undo", true)?;
    assert!(matches!(
        t.navigate(input(&t, A, 2)?, t.root(), &budget),
        Err(Fault::Command(Failure::Denied))
    ));
    t.restrict(A, "editor.history.undo", false)?;
    let mut deny = input(&t, A, 3)?;
    deny.source = Source::Agent;
    assert!(t.undo(deny, &budget).is_err());
    t.policy(
        A,
        Access {
            read_only: true,
            ..WRITE
        },
    )?;
    assert!(t.undo(input(&t, A, 4)?, &budget).is_err());
    t.policy(A, WRITE)?;
    let saved = t.view(A)?.view().clone();
    let version = t.snapshot().version();
    t.limits(Limits {
        groups: 1,
        ..Default::default()
    })?;
    assert!(matches!(add(&mut t, 1000, "y"), Err(Fault::Limit)));
    budget.cancel();
    assert!(matches!(
        t.undo(input(&t, A, 3)?, &budget),
        Err(Fault::Command(Failure::Cancelled))
    ));
    assert_eq!(value(&t), "x");
    assert_eq!(t.current(), x);
    assert_eq!(&saved, t.view(A)?.view());
    assert_eq!(version, t.snapshot().version());
    t.validate()
}
