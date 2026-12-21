//! Independent flat-string tree oracle and hostile input decoder.
use axiom_core::{
    Byte, TextBuffer,
    command::{Access, Arg, Budget, Call, Registry, Source},
    cursor::SelectionSet,
    history::{self, store::*, *},
};
use proptest::{
    prelude::*,
    test_runner::{Config, RngSeed, TestCaseResult},
};
use ropey as _;
use unicode_segmentation::UnicodeSegmentation;
const KEY: Key = Key {
    workspace: 1,
    document: 2,
    history: 3,
};
const VIEW: ViewId = ViewId(0);
const POLICY: Policy = Policy {
    enabled: true,
    workspace: true,
    document: true,
    protected: true,
    bytes: 4 << 20,
};
fn fresh<'a>(r: &'a Registry, text: &str) -> history::Result<Timeline<'a>> {
    let mut t = Timeline::new(r, KEY, TextBuffer::from_text(text)?, Limits::default())?;
    t.attach(
        VIEW,
        SelectionSet::new(t.snapshot(), Byte(0))?,
        Access {
            read: true,
            write: true,
            interact: true,
            ..Default::default()
        },
    )?;
    Ok(t)
}
fn input(t: &Timeline<'_>) -> history::Result<Input> {
    Ok(Input {
        view: VIEW,
        base: t.view(VIEW)?.stamp(),
        source: Source::Keyboard,
        millis: 0,
    })
}
struct State {
    text: String,
    parent: usize,
    selected: Option<usize>,
    caret: usize,
}
fn inserted(text: &str, at: usize, part: &str) -> (String, usize) {
    let mut out = text.to_owned();
    out.insert_str(at, part);
    let next = out
        .grapheme_indices(true)
        .map(|(i, _)| i)
        .find(|&i| i >= at + part.len())
        .unwrap_or(out.len());
    (out, next)
}
pub(crate) fn scenario(data: &[u8]) -> TestCaseResult {
    let r = Registry::with_history()?;
    let budget = Budget::default();
    let mut t = fresh(&r, "🧩\r\n")?;
    let mut states = vec![State {
        text: "🧩\r\n".to_owned(),
        parent: 0,
        selected: None,
        caret: 0,
    }];
    let mut i = 0;
    for &op in data.iter().take(48) {
        let before = t.snapshot().version();
        let call = input(&t)?;
        let mut moved = true;
        match op % 12 {
            0 if i > 0 => {
                t.undo(call, &budget)?;
                let parent = states[i].parent;
                states[parent].selected = Some(i);
                i = parent;
            }
            1 if states[i].selected.is_some() => {
                t.redo(call, &budget)?;
                i = states[i]
                    .selected
                    .ok_or_else(|| TestCaseError::fail("missing child"))?;
            }
            2 => {
                let target = usize::from(op / 12) % states.len();
                moved = target != i;
                t.navigate(call, NodeId(target as u64), &budget)?;
                let mut path = vec![];
                let mut cursor = target;
                while cursor != 0 {
                    path.push(cursor);
                    cursor = states[cursor].parent;
                }
                while i != 0 && !path.contains(&i) {
                    let p = states[i].parent;
                    states[p].selected = Some(i);
                    i = p;
                }
                for &child in path.iter().rev() {
                    let parent = states[child].parent;
                    states[parent].selected = Some(child)
                }
                i = target;
            }
            3 => {
                moved = false;
                let mut denied = call;
                denied.source = Source::Agent;
                prop_assert!(
                    t.execute(denied, Call::new("editor.text.tab"), &budget)
                        .is_err()
                );
            }
            4 => {
                moved = false;
                let bytes = checkpoint(&t, POLICY)?;
                let mut reopened = fresh(&r, &states[i].text)?;
                restore(&mut reopened, POLICY, &bytes)?;
                prop_assert_eq!(reopened.current(), t.current());
                prop_assert_eq!(reopened.groups(), t.groups());
                prop_assert_eq!(checkpoint(&reopened, POLICY)?, bytes);
            }
            _ => {
                let original = &states[i];
                let pos = original.caret;
                let (text, caret) = if op % 12 == 5 && pos > 0 {
                    t.boundary();
                    t.execute(call, Call::new("editor.text.delete_backward"), &budget)?;
                    let mut text = original.text.clone();
                    let start = text[..pos]
                        .grapheme_indices(true)
                        .next_back()
                        .map_or(0, |(x, _)| x);
                    text.replace_range(start..pos, "");
                    let new = text
                        .grapheme_indices(true)
                        .map(|(x, _)| x)
                        .find(|&x| x >= start)
                        .unwrap_or(text.len());
                    (text, new)
                } else {
                    let part = ["x", "中", "\r", "\n", "🇰🇿", "\u{301}", "👩🏽‍💻", "\0"]
                        [usize::from(op / 12) % 8];
                    let cmd = Call {
                        arg: Arg::Text(part),
                        ..Call::new("editor.text.insert")
                    };
                    let one = inserted(&original.text, pos, part);
                    if op % 12 == 6 {
                        let mut group = t.begin(VIEW, Source::Keyboard, None)?;
                        group.append(1, cmd, &budget)?;
                        group.append(2, cmd, &budget)?;
                        group.finish();
                        inserted(&one.0, one.1, part)
                    } else {
                        t.boundary();
                        t.execute(call, cmd, &budget)?;
                        one
                    }
                };
                let id = states.len();
                states[i].selected = Some(id);
                states.push(State {
                    text,
                    parent: i,
                    selected: None,
                    caret,
                });
                i = id;
            }
        }
        prop_assert_eq!(t.snapshot().version().revision() > before.revision(), moved);
        prop_assert_eq!(t.current(), NodeId(i as u64));
        prop_assert_eq!(
            t.redo_target(),
            states[i].selected.map(|x| NodeId(x as u64))
        );
        prop_assert_eq!(
            t.view(VIEW)?.view().primary().selection.head.byte,
            Byte(states[i].caret)
        );
        prop_assert!(
            t.snapshot()
                .chunks()
                .flat_map(str::bytes)
                .eq(states[i].text.bytes())
        );
        prop_assert_eq!(t.groups(), states.len() - 1);
    }
    t.validate()?;
    let keep = t.current();
    let active = states[i].text.clone();
    t.prune(keep)?;
    t.validate()?;
    prop_assert!(
        t.snapshot()
            .chunks()
            .flat_map(str::bytes)
            .eq(active.bytes())
    );
    Ok(())
}

// Mutate a framed synthetic image and recompute the non-security checksum
// independently to reach structural checks past the corruption detector.
pub(crate) fn hostile(data: &[u8]) -> TestCaseResult {
    let r = Registry::with_history()?;
    let mut t = fresh(&r, "")?;
    t.execute(input(&t)?, Call::new("editor.text.tab"), &Budget::default())?;
    let mut bytes = checkpoint(&t, POLICY)?;
    let n = bytes.len() - 4;
    for pair in data.chunks_exact(2) {
        let at = 64 + usize::from(pair[0]) % (n - 64);
        bytes[at] ^= pair[1]
    }
    let (mut a, mut b) = (1u32, 0u32);
    for byte in &bytes[..n] {
        a = (a + u32::from(*byte)) % 65521;
        b = (b + a) % 65521
    }
    bytes[n..].copy_from_slice(&((b << 16) | a).to_le_bytes());
    let mut other = fresh(&r, "\t")?;
    let stamp = other.view(VIEW)?.stamp();
    if restore(&mut other, POLICY, &bytes).is_err() {
        prop_assert_eq!(other.groups(), 0);
        prop_assert_eq!(other.view(VIEW)?.stamp(), stamp);
    }
    other.validate()?;
    prop_assert!(
        other
            .snapshot()
            .chunks()
            .flat_map(str::bytes)
            .eq(b"\t".iter().copied())
    );
    Ok(())
}
proptest! {
 #![proptest_config(Config{cases:256,rng_seed:RngSeed::Fixed(8008),..Config::default()})]
 #[test]
 fn branches(data in prop::collection::vec(any::<u8>(),1..33)){scenario(&data)?;}
 #[test]
 fn records(data in prop::collection::vec(any::<u8>(),1..49)){hostile(&data)?;}
}
