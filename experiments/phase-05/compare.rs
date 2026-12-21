//! Standalone E1 probe. See docs/engineering/TEXT_BUFFER.md for reproduction.
use std::{hint::black_box, time::Instant};
fn next(seed: &mut u64, len: usize) -> usize {
    *seed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    (*seed >> 32) as usize % len
}
fn check() {
    let tokens = [
        "a",
        "Қ",
        "中",
        "👩🏽‍💻",
        "\n",
        "\r",
        "\r\n",
        "ا",
        "e\u{301}",
        "🇰🇿",
        "",
    ];
    for id in 0..10000 {
        let mut seed = id;
        let mut text = "x\r\n😀e\u{301}日本語".repeat(4);
        let mut a = ropey::Rope::from_str(&text);
        let mut b = crop::Rope::from(text.as_str());
        let mut history = std::collections::VecDeque::new();
        let keep = [0, 8, 64][id as usize % 3];
        let mut revision = 0;
        let mut edits = 0;
        for step in 0..100 {
            if keep > 0 {
                history.push_back((text.clone(), a.clone(), b.clone()));
                if history.len() > keep {
                    history.pop_front();
                }
            }
            let positions: Vec<_> = text
                .char_indices()
                .map(|x| x.0)
                .chain([text.len()])
                .filter(|&i| !(text[..i].ends_with('\r') && text[i..].starts_with('\n')))
                .collect();
            let i = next(&mut seed, positions.len());
            let j = (i + next(&mut seed, 3)).min(positions.len() - 1);
            let (l, r) = (positions[i], positions[j]);
            let sub = tokens[next(&mut seed, tokens.len())];
            let original = (text.clone(), a.clone(), b.clone());
            let x = a.byte_to_char(l);
            assert_eq!(a.char_to_byte(x), l);
            assert_eq!(a.char_to_utf16_cu(x), text[..l].encode_utf16().count());
            assert_eq!(b.utf16_code_unit_of_byte(l), a.char_to_utf16_cu(x));
            assert_eq!(b.byte_of_utf16_code_unit(a.char_to_utf16_cu(x)), l);
            text.replace_range(l..r, sub);
            a.remove(x..a.byte_to_char(r));
            a.insert(x, sub);
            b.replace(l..r, sub);
            let changed = text != original.0;
            revision += usize::from(changed);
            edits += usize::from(a != original.1);
            assert_eq!(changed, b != original.2);
            assert_eq!(revision, edits);
            let edge = l + sub.len();
            assert_eq!(a.char_to_byte(a.byte_to_char(edge)), edge);
            assert_eq!(
                b.utf16_code_unit_of_byte(edge),
                text[..edge].encode_utf16().count()
            );
            if step % 8 == 0 {
                let redo = (text.clone(), a.clone(), b.clone());
                // Inverse on raw scalar offsets, even if a new CRLF spans the seam.
                a.remove(x..a.byte_to_char(edge));
                a.insert(x, &original.0[l..r]);
                b.replace(l..edge, &original.0[l..r]);
                assert_eq!(a, original.1);
                assert_eq!(b, original.2);
                (text, a, b) = redo;
            }
            if step % 8 == 1 && !text.is_empty() {
                // Two disjoint base-coordinate insertions, then branch from original.
                let mut left = a.clone();
                let mut right = b.clone();
                let expected = format!("λ{text}!");
                left.insert(left.len_chars(), "!");
                left.insert(0, "λ");
                right.replace(text.len()..text.len(), "!");
                right.replace(0..0, "λ");
                assert!(left == expected.as_str() && right.to_string() == expected);
            }
            assert_eq!(a.len_lines(), text.matches('\n').count() + 1);
            assert_eq!(
                b.line_len() + usize::from(text.is_empty() || text.ends_with('\n')),
                a.len_lines()
            );
            assert!(a == text.as_str() && b.to_string() == text, "{id}/{step}");
        }
        for (s, old_a, old_b) in history {
            assert!(old_a == s.as_str() && old_b.to_string() == s);
        }
    }
    println!("10000 histories passed");
}
fn main() {
    let backend = std::env::args().nth(1).unwrap_or_default();
    if backend.is_empty() {
        return check();
    }
    let bytes = 100 * 1024 * 1024;
    let text = "a🙂\r\nX".repeat(bytes / 8);
    let mut seed = 1901;
    macro_rules! bench {
        ($initial:expr,$r:ident,$i:ident,$edit:block) => {{
            let mut $r = $initial;
            drop(text);
            let mut snapshots = std::collections::VecDeque::new();
            let start = Instant::now();
            for k in 0..10000 {
                if k % 100 == 0 {
                    snapshots.push_back($r.clone());
                    if snapshots.len() > 64 {
                        snapshots.pop_front();
                    }
                }
                let $i = next(&mut seed, bytes / 8) * 8;
                $edit
            }
            println!("{} us", start.elapsed().as_micros());
            black_box(($r, snapshots));
        }};
    }
    match backend.as_str() {
        "ropey" => bench!(ropey::Rope::from_str(&text), r, i, {
            let c = r.byte_to_char(i);
            r.remove(c..c + 1);
            r.insert(c, "b");
        }),
        "crop" => bench!(crop::Rope::from(text.as_str()), r, i, {
            r.replace(i..i + 1, "b");
        }),
        _ => panic!("unknown backend"),
    }
}
