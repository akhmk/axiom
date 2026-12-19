//! Flat Unicode model and malformed input scenarios shared with libFuzzer.
use axiom_core::{
    Byte, TextBuffer,
    command::{keys::*, *},
    cursor::SelectionSet,
};
use proptest::{
    prelude::*,
    test_runner::{Config, RngSeed},
};
use ropey as _;
use unicode_segmentation::UnicodeSegmentation;

pub(crate) fn scenario(data: &[u8]) -> Result<(), TestCaseError> {
    let r = Registry::new()?;
    let mut text = "a\r\n👩🏽‍💻e\u{301}Қ".to_owned();
    let mut at = 0;
    let mut b = TextBuffer::from_text(&text)?;
    let access = Access {
        read: true,
        interact: true,
        write: true,
        ..Default::default()
    };
    let mut s = Session::new(&r, SelectionSet::new(b.view(), Byte(0))?, access)?;
    let budget = Budget::default();
    let src = Source::Keyboard;
    let mut map = Bindings::default();
    let key = Stroke(Key::Logical('x'), 2);
    let right = Call::new("editor.cursor.right");
    let tab = Call::new("editor.text.tab");
    map.bind(
        &r,
        &[key, key],
        Scope {
            focus: None,
            mode: None,
            layer: Layer::User,
        },
        right,
    )?;
    let mut keys = map.resolver(50)?;
    for chunk in data.chunks(4).take(48) {
        let code = chunk[0];
        let n = usize::from(*chunk.get(1).unwrap_or(&0) % 4) + 1;
        let mut edges: Vec<_> = text.grapheme_indices(true).map(|(pos, _)| pos).collect();
        edges.push(text.len());
        let i = edges
            .binary_search(&at)
            .map_err(|_| TestCaseError::fail("broken grapheme"))?;
        let end = edges[(i + n).min(edges.len() - 1)];
        let start = edges[i.saturating_sub(n)];
        let old = s.stamp();
        let view = s.view().clone();
        let mut must_preserve = false;
        match code % 13 {
            0 | 1 => {
                let forward = code % 13 == 0;
                let mut c = if forward {
                    right
                } else {
                    Call::new("editor.cursor.left")
                };
                c.count = n;
                s.dispatch(&mut b, src, c, &budget)?;
                at = if forward { end } else { start };
            }
            2 | 3 => {
                let forward = code % 13 == 2;
                let mut c = Call::new(if forward {
                    "editor.text.delete_forward"
                } else {
                    "editor.text.delete_backward"
                });
                c.count = n;
                s.dispatch(&mut b, src, c, &budget)?;
                if forward {
                    text.replace_range(at..end, "")
                } else {
                    text.replace_range(start..at, "");
                    at = start
                }
            }
            4 => {
                let t = ["x", "😀", "\r\n", "中"][n - 1];
                let c = Call {
                    arg: Arg::Text(t),
                    count: n,
                    ..Call::new("editor.text.insert")
                };
                s.dispatch(&mut b, src, c, &budget)?;
                text.insert_str(at, &t.repeat(n));
                at += t.len() * n;
            }
            5 => {
                let bad = Call::new(std::str::from_utf8(chunk).unwrap_or(""));
                prop_assert!(s.dispatch(&mut b, src, bad, &budget).is_err());
                let envelope = Envelope {
                    request_id: 0,
                    id: if n == 1 {
                        chunk
                    } else {
                        b"editor.multicursor.add"
                    },
                    major: 1,
                    count: None,
                    fields: &[("byte", chunk)],
                };
                let _ = s.decode(old, envelope);
                must_preserve = true;
            }
            6 => {
                let m = Macro::import(&r, &[tab])?;
                prop_assert_eq!(
                    s.play(&mut b, Source::Agent, &m, &budget, drop).failure,
                    Some(Failure::Denied)
                );
                must_preserve = true;
            }
            7 => {
                let mut c = right;
                c.count = if n == 1 { 0 } else { usize::MAX };
                prop_assert!(s.dispatch(&mut b, src, c, &budget).is_err());
                must_preserve = true;
            }
            8 => {
                let plan = s.prepare(
                    b.view(),
                    src,
                    Request {
                        base: old,
                        call: tab,
                    },
                )?;
                s.policy(access)?;
                prop_assert!(matches!(
                    s.apply(&mut b, plan, &budget),
                    Err(Failure::Stale)
                ));
                must_preserve = true;
            }
            9 => {
                let ctx = Context {
                    stamp: old,
                    mode: s.mode(),
                    focus: 0,
                };
                prop_assert_eq!(keys.press(ctx, key, 0, false)?, Resolution::Pending);
                let result = keys.press(ctx, key, n as u64, false)?;
                prop_assert!(matches!(result, Resolution::Match(_)));
                must_preserve = true;
            }
            10 => {
                let seq = s.sequence(&mut b, src, &[tab, right], true, &budget, drop);
                prop_assert_eq!(seq.failure, Some(Failure::Unsupported));
                must_preserve = true;
            }
            11 => {
                let mut step = tab;
                step.count = n;
                let m = Macro::import(&r, &[step])?;
                prop_assert_eq!(s.play(&mut b, src, &m, &budget, drop).completed, 1);
                text.insert_str(at, &"\t".repeat(n));
                at += n;
            }
            _ => {
                let c = Call {
                    arg: Arg::Text("bad"),
                    ..right
                };
                prop_assert!(Macro::import(&r, &[c]).is_err());
                prop_assert!(s.dispatch(&mut b, src, c, &budget).is_err());
                must_preserve = true;
            }
        }
        if must_preserve {
            prop_assert_eq!(&view, s.view());
            prop_assert_eq!(old.version(), b.version())
        }
        prop_assert_eq!(s.view().version(), b.version());
        prop_assert_eq!(s.view().primary().selection.range(), Byte(at)..Byte(at));
        prop_assert!(b.view().chunks().flat_map(str::bytes).eq(text.bytes()));
    }
    Ok(())
}
proptest! {
 #![proptest_config(Config{cases:512,rng_seed:RngSeed::Fixed(7007),..Config::default()})]
 #[test]
 fn histories(data in prop::collection::vec(any::<u8>(),1..193)){scenario(&data)?;}
 #[test]
 fn malformed(id in ".{0,140}"){
 let r=Registry::new()?;
 if !valid_id(&id){prop_assert!(matches!(r.lookup(&id),Err(Failure::Identifier)))}
 }
}
