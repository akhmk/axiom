//! End-to-end dispatch against real snapshots and views.
use axiom_core::{
    Byte, Line, Position, Scalar, TextBuffer,
    command::{keys::*, *},
    cursor::{Collapse, SelectionSet},
};
use std::time::Instant;
use {proptest as _, ropey as _, unicode_segmentation as _};
const USER: Source = Source::Keyboard;
const ACCESS: Access = Access {
    read: true,
    write: true,
    interact: true,
    disabled: false,
    read_only: false,
};
fn session<'a>(r: &'a Registry, b: &TextBuffer) -> Result<Session<'a>, Failure> {
    Session::new(r, SelectionSet::new(b.view(), Byte(0))?, ACCESS)
}
fn text(b: &TextBuffer) -> String {
    b.view().chunks().collect()
}
fn call<'a>(id: &'a str, arg: Arg<'a>) -> Call<'a> {
    Call {
        arg,
        ..Call::new(id)
    }
}
const ADD: &str = "editor.multicursor.add";
const INSERT: &str = "editor.text.insert";
const RIGHT: &str = "editor.cursor.right";

#[test]
fn deferred_work_never_holds_a_writer_or_reuses_old_grants() -> Result<(), Failure> {
    let r = Registry::new()?;
    let mut b = TextBuffer::new()?;
    let mut s = session(&r, &b)?;
    let make = |s: &Session<'_>, b: &TextBuffer| {
        s.prepare(
            b.view(),
            USER,
            Request {
                base: s.stamp(),
                call: Call::new("editor.text.tab"),
            },
        )?
        .defer(Budget::default(), 10)
    };
    let waiting = make(&s, &b)?;
    let worker = waiting.progress();
    worker.report(8)?;
    worker.report(2)?;
    assert_eq!(worker.read(), (8, 10));
    assert_eq!(worker.report(11), Err(Failure::Arguments));
    waiting.cancel();
    assert_eq!(worker.report(10), Err(Failure::Cancelled));
    assert_eq!(
        waiting.complete(&mut s, &mut b, Ok(())).err(),
        Some(Failure::Cancelled)
    );
    assert_eq!(
        make(&s, &b)?
            .complete(&mut s, &mut b, Err(Failure::Conflict))
            .err(),
        Some(Failure::Conflict)
    );
    let waiting = make(&s, &b)?;
    s.policy(Access::default())?;
    assert_eq!(
        waiting.complete(&mut s, &mut b, Ok(())).err(),
        Some(Failure::Denied)
    );
    s.policy(ACCESS)?;
    let waiting = make(&s, &b)?;
    assert!(b.view().is_empty());
    make(&s, &b)?.complete(&mut s, &mut b, Ok(()))?;
    assert_eq!(
        waiting.complete(&mut s, &mut b, Ok(())).err(),
        Some(Failure::Stale)
    );
    assert_eq!(text(&b), "\t");
    Ok(())
}

#[test]
fn denied_prefix_and_override_do_not_shadow_allowed_keys() -> Result<(), Failure> {
    let r = Registry::new()?;
    let b = TextBuffer::new()?;
    let mut s = session(&r, &b)?;
    let mut map = Bindings::default();
    let a = Stroke(Key::Logical('a'), 2);
    let core = Scope {
        layer: Layer::Builtin,
        focus: None,
        mode: None,
    };
    let user = Scope {
        layer: Layer::User,
        ..core
    };
    let tab = Call::new("editor.text.tab");
    map.bind(&r, &[a], core, Call::new(RIGHT))?;
    map.bind(&r, &[a], user, tab)?;
    map.bind(&r, &[a, a], user, tab)?;
    let mut keys = map.resolver(50)?;
    assert_eq!(
        keys.press(
            Context {
                session: &s,
                focus: 1
            },
            a,
            0,
            false
        )?,
        Resolution::Ambiguous
    );
    s.restrict(tab.id, true)?;
    let ctx = Context {
        session: &s,
        focus: 1,
    };
    assert_eq!(keys.tick(ctx, 50), Some(Resolution::Cancelled));
    assert_eq!(
        keys.press(ctx, a, 51, false)?,
        Resolution::Match(Step {
            id: RIGHT,
            count: 1
        })
    );
    Ok(())
}

#[test]
fn catalogue() -> Result<(), Failure> {
    let mut r = Registry::new()?;
    for id in ["", "a", "A.b", "a..b", "a.b-", "a.с", "a.1"] {
        assert!(!valid_id(id))
    }
    let ext = "ext.acme.tools.jump";
    assert_eq!(r.reserve("acme.tools", RIGHT, 1), Err(Failure::Denied));
    r.reserve("acme.tools", ext, 1)?;
    assert_eq!(r.reserve("acme.tools", ext, 2), Err(Failure::Duplicate));
    assert!(matches!(r.lookup(ext), Err(Failure::Unsupported)));
    r.expire(1);
    assert!(matches!(r.lookup(ext), Err(Failure::Unknown)));
    let budget = Budget::default();
    for d in r.commands() {
        let mut b = TextBuffer::from_text("one two\r\nthree")?;
        let mut s = session(&r, &b)?;
        if d.schema() == Schema::Selection {
            s.dispatch(&mut b, USER, call(ADD, Arg::At(Byte(4))), &budget)?;
        }
        if d.id == "editor.text.replace" {
            s.dispatch(&mut b, USER, Call::new("editor.selection.word"), &budget)?;
        }
        if d.id == "editor.mode.exit" {
            s.dispatch(
                &mut b,
                USER,
                call("editor.mode.enter", Arg::Mode(Mode::Insert)),
                &budget,
            )?;
        }
        let arg = match d.schema() {
            Schema::Empty => Arg::None,
            Schema::Text => Arg::Text("one"),
            Schema::Byte => Arg::At(Byte(4)),
            Schema::Position => Arg::Position(Position {
                line: Line(1),
                column: Scalar(0),
            }),
            Schema::Selection => Arg::Id(s.view().cursors()[1].id),
            Schema::Edge => Arg::Edge(Collapse::End),
            Schema::Mode => Arg::Mode(Mode::Normal),
        };
        let event = s.dispatch(&mut b, USER, call(d.id, arg), &budget)?;
        assert_eq!(event.id, d.id);
        assert_eq!(event.state.version(), b.version());
        assert_eq!(s.view().version(), b.version());
    }
    Ok(())
}
#[test]
fn denial_stale_and_replay() -> Result<(), Failure> {
    let r = Registry::new()?;
    let mut b = TextBuffer::from_text("a👋")?;
    let mut s = session(&r, &b)?;
    let budget = Budget::default();
    let c = call(INSERT, Arg::Text("private"));
    let req = Request {
        base: s.stamp(),
        call: c,
    };
    let plan = s.prepare(b.view(), USER, req)?;
    let mut other = session(&r, &b)?;
    assert!(matches!(
        other.apply(&mut b, plan, &budget),
        Err(Failure::Stale)
    ));
    let plan = s.prepare(b.view(), USER, req)?;
    s.dispatch(&mut b, Source::Pointer, Call::new(RIGHT), &budget)?;
    assert!(matches!(
        s.apply(&mut b, plan, &budget),
        Err(Failure::Stale)
    ));
    let saved = s.view().clone();
    let plan = s.prepare(
        b.view(),
        USER,
        Request {
            base: s.stamp(),
            call: c,
        },
    )?;
    s.policy(Access {
        write: false,
        ..ACCESS
    })?;
    assert!(matches!(
        s.apply(&mut b, plan, &budget),
        Err(Failure::Denied)
    ));
    for (a, err) in [
        (Access::default(), Failure::Denied),
        (
            Access {
                read_only: true,
                ..ACCESS
            },
            Failure::Unavailable,
        ),
        (
            Access {
                disabled: true,
                ..ACCESS
            },
            Failure::Disabled,
        ),
    ] {
        s.policy(a)?;
        assert_eq!(s.dispatch(&mut b, USER, c, &budget).err(), Some(err));
    }
    s.policy(ACCESS)?;
    for src in [Source::Agent, Source::Extension] {
        assert!(matches!(
            s.dispatch(&mut b, src, c, &budget),
            Err(Failure::Denied)
        ))
    }
    assert!(matches!(
        s.dispatch(&mut b, USER, c, &Budget::until(Instant::now())),
        Err(Failure::Timeout)
    ));
    budget.cancel();
    assert!(matches!(
        s.dispatch(&mut b, USER, c, &budget),
        Err(Failure::Cancelled)
    ));
    assert_eq!(&saved, s.view());
    assert_eq!(text(&b), "a👋");
    let plan = s.prepare(
        b.view(),
        USER,
        Request {
            base: s.stamp(),
            call: c,
        },
    )?;
    let before = b.snapshot();
    let delta = b.append(b.version(), "!")?;
    assert!(matches!(
        s.apply(&mut b, plan, &Budget::default()),
        Err(Failure::Stale)
    ));
    s.remap(&before, b.view(), &delta)?;
    assert_eq!(s.view().version(), b.version());
    Ok(())
}
#[test]
fn editing_and_history() -> Result<(), Failure> {
    let r = Registry::new()?;
    let mut b = TextBuffer::from_text("a\r\n")?;
    let mut s = session(&r, &b)?;
    let budget = Budget::default();
    s.dispatch(&mut b, USER, call(ADD, Arg::At(Byte(3))), &budget)?;
    let before = s.view().clone();
    let event = s.dispatch(&mut b, USER, Call::new("editor.text.duplicate"), &budget)?;
    let h = event.history.ok_or(Failure::Unavailable)?;
    assert_eq!(h.before, before);
    assert_eq!(&h.after, s.view());
    assert_eq!(h.original.chunks().collect::<String>(), "a\r\n");
    assert_eq!(h.delta.after(), b.version());
    assert_eq!(text(&b), "a\r\na\r\n\r\n");
    s.dispatch(&mut b, USER, Call::new("editor.text.newline"), &budget)?;
    assert_eq!(text(&b), "a\r\na\r\n\r\n\r\n");
    let mut b = TextBuffer::from_text("👩🏽‍💻ab 👩🏽‍💻ab")?;
    let mut s = session(&r, &b)?;
    s.dispatch(
        &mut b,
        USER,
        call("editor.multicursor.all", Arg::Text("👩🏽‍💻")),
        &budget,
    )?;
    assert_eq!(s.view().cursors().len(), 2);
    let event = s.dispatch(
        &mut b,
        Source::Assistive,
        call("editor.text.replace", Arg::Text("Z")),
        &budget,
    )?;
    assert_eq!(
        event
            .history
            .ok_or(Failure::Unavailable)?
            .delta
            .changes()
            .len(),
        2
    );
    assert_eq!(text(&b), "Zab Zab");
    s.dispatch(
        &mut b,
        USER,
        Call {
            count: 2,
            ..Call::new("editor.text.delete_forward")
        },
        &budget,
    )?;
    assert_eq!(text(&b), "Z Z");
    Ok(())
}
#[test]
fn recording_and_composition() -> Result<(), Failure> {
    let r = Registry::new()?;
    let mut b = TextBuffer::new()?;
    let mut s = session(&r, &b)?;
    let budget = Budget::default();
    let tab = Call::new("editor.text.tab");
    s.record()?;
    assert_eq!(s.record(), Err(Failure::Recursion));
    assert!(matches!(
        s.dispatch(&mut b, USER, call(INSERT, Arg::Text("secret")), &budget),
        Err(Failure::Denied)
    ));
    s.dispatch(&mut b, USER, tab, &budget)?;
    s.dispatch(&mut b, USER, tab, &budget)?;
    let m = s.stop()?;
    assert_eq!(m.steps().len(), 2);
    s.repeat(&mut b, USER, &budget)?;
    assert_eq!(text(&b), "\t\t\t");
    assert!(matches!(
        Macro::import(&r, &[Call::new("macro.play")]),
        Err(Failure::Recursion)
    ));
    assert!(matches!(
        Macro::import(&r, &[tab; 257]),
        Err(Failure::Limit)
    ));
    let cancel = budget.clone();
    let result = s.play(&mut b, USER, &m, &budget, |event| {
        assert!(event.playback);
        cancel.cancel()
    });
    assert_eq!(
        result,
        Sequence {
            completed: 1,
            failure: Some(Failure::Cancelled)
        }
    );
    let budget = Budget::default();
    let bad = Call::new("unknown.test");
    assert_eq!(
        s.sequence(&mut b, USER, &[tab, bad], true, &budget, drop)
            .completed,
        0
    );
    assert_eq!(
        s.sequence(&mut b, USER, &[tab, bad], false, &budget, drop),
        Sequence {
            completed: 1,
            failure: Some(Failure::Unknown)
        }
    );
    assert_eq!(text(&b), "\t".repeat(5));
    s.policy(Access {
        write: false,
        ..ACCESS
    })?;
    assert!(matches!(
        s.repeat(&mut b, USER, &budget),
        Err(Failure::Denied)
    ));
    assert_eq!(
        s.play(&mut b, USER, &m, &budget, drop).failure,
        Some(Failure::Denied)
    );
    Ok(())
}
#[test]
fn keys_modes_wire() -> Result<(), Failure> {
    let r = Registry::new()?;
    let mut b = TextBuffer::from_text("a")?;
    let mut s = session(&r, &b)?;
    let budget = Budget::default();
    let enter = call("editor.mode.enter", Arg::Mode(Mode::Normal));
    s.dispatch(&mut b, USER, enter, &budget)?;
    assert!(matches!(
        s.dispatch(&mut b, USER, enter, &budget),
        Err(Failure::Transition)
    ));
    assert_eq!(s.mode(), Mode::Normal);
    let ctx = Context {
        focus: 5,
        session: &s,
    };
    let scope = Scope {
        focus: None,
        mode: Some(Mode::Normal),
        layer: Layer::User,
    };
    let a = Stroke(Key::Physical(4), 2);
    let mut map = Bindings::default();
    let right = Call::new(RIGHT);
    let left = Call::new("editor.cursor.left");
    map.bind(
        &r,
        &[a],
        Scope {
            layer: Layer::Builtin,
            ..scope
        },
        left,
    )?;
    map.bind(&r, &[a], scope, right)?;
    assert_eq!(map.bind(&r, &[a], scope, left), Err(Failure::Conflict));
    map.bind(&r, &[a, a], scope, left)?;
    let mut keys = map.resolver(200)?;
    assert_eq!(keys.press(ctx, a, 0, false)?, Resolution::Ambiguous);
    assert_eq!(keys.tick(ctx, 199), None);
    assert_eq!(
        keys.tick(ctx, 200),
        Some(Resolution::Match(Step {
            id: RIGHT,
            count: 1
        }))
    );
    keys.press(ctx, a, 201, false)?;
    assert_eq!(
        keys.press(ctx, a, 202, false)?,
        Resolution::Match(Step {
            id: left.id,
            count: 1
        })
    );
    keys.press(ctx, a, 203, false)?;
    assert_eq!(
        keys.tick(Context { focus: 7, ..ctx }, 210),
        Some(Resolution::Cancelled)
    );
    assert_eq!(keys.press(ctx, a, 222, true)?, Resolution::Miss);
    let env = Envelope {
        request_id: 0,
        id: INSERT.as_bytes(),
        major: 1,
        count: None,
        fields: &[("text", b"x")],
    };
    let req = s.decode(s.stamp(), env)?;
    let p = s.prepare(b.view(), USER, req)?;
    s.apply(&mut b, p, &budget)?;
    assert_eq!(text(&b), "xa");
    for fields in [
        &[("origin", b"x".as_slice())][..],
        &[("text", b"\xff".as_slice())],
        &[("text", b"a".as_slice()), ("text", b"b".as_slice())],
    ] {
        assert!(
            s.decode(
                s.stamp(),
                Envelope {
                    request_id: 1,
                    id: INSERT.as_bytes(),
                    major: 1,
                    count: None,
                    fields
                }
            )
            .is_err()
        );
    }
    Ok(())
}

#[test]
fn restrictions_survive_bindings_macros_and_composition() -> Result<(), Failure> {
    let r = Registry::new()?;
    let mut b = TextBuffer::from_text("first\nsecond")?;
    let mut s = session(&r, &b)?;
    let budget = Budget::default();
    let tab = Call::new("editor.text.tab");
    let m = Macro::import(&r, &[tab])?;
    let plan = s.prepare(
        b.view(),
        USER,
        Request {
            base: s.stamp(),
            call: tab,
        },
    )?;
    s.restrict(tab.id, true)?;
    assert!(matches!(
        s.apply(&mut b, plan, &budget),
        Err(Failure::Denied)
    ));
    assert_eq!(
        s.play(&mut b, USER, &m, &budget, drop).failure,
        Some(Failure::Denied)
    );
    let scope = Scope {
        focus: None,
        mode: None,
        layer: Layer::Workspace,
    };
    assert_eq!(
        Bindings::default().bind(&r, &[Stroke(Key::Named(0), 2)], scope, tab),
        Err(Failure::Denied)
    );
    s.restrict(tab.id, false)?;
    let steps = [tab, call(ADD, Arg::At(Byte(2)))];
    assert_eq!(
        s.sequence(&mut b, USER, &steps, false, &budget, drop),
        Sequence {
            completed: 1,
            failure: Some(Failure::Stale)
        }
    );
    assert_eq!(text(&b), "\tfirst\nsecond");
    let over = Call { count: 6000, ..tab };
    assert!(matches!(
        Macro::import(&r, &[over, over]),
        Err(Failure::Limit)
    ));
    Ok(())
}
