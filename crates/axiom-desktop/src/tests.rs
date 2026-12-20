//! Geometry regressions exercise actual system shaping. Exact bitmaps vary by platform.
use super::*;
use crate::{
    layout::Error,
    scene::{Canvas, Caret, Decoration, Paint},
};
use axiom_core::{
    Byte, TextBuffer,
    cursor::{Selection, SelectionSet},
};
use cosmic_text::{PhysicalGlyph, Wrap};
use proptest::{
    prelude::*,
    test_runner::{Config, RngSeed, TestRunner},
};
use std::rc::Rc;

fn viewport() -> Viewport {
    Viewport::new(1000, 300, 1., Font::default()).unwrap()
}
#[derive(Default)]
struct Recording {
    rects: Vec<[f32; 4]>,
    glyphs: usize,
}
impl Canvas for Recording {
    fn rect(&mut self, r: [f32; 4], _: [u8; 4]) {
        assert!(r.iter().all(|x| x.is_finite()) && r[2] >= 0. && r[3] > 0.);
        self.rects.push(r);
    }
    fn glyph(&mut self, _: PhysicalGlyph) {
        self.glyphs += 1
    }
}
#[test]
fn geometry_matrix() -> Result<()> {
    let mut layout = Layout::new().unwrap();
    let source = "fn f() -> bool { a != b }\r\nҚазақ кириллица Łé\t字 한국 日本\n👩🏽‍💻 😃 ❤️ 𐐀\nabc אבג مرحبا\n\nend";
    let b = TextBuffer::from_text(source)?;
    let s = b.view();
    let set = SelectionSet::from_selections(
        s,
        &[
            Selection::new(Byte(10), Byte(1)),
            Selection::new(Byte(27), s.end()),
        ],
        0,
        10,
    )?;
    for scale in [1., 1.25, 1.5, 1.75, 2., 3.] {
        for size in [12., 18.] {
            let font = Font {
                size,
                ligatures: size > 15.,
                ..Default::default()
            };
            let mut v = Viewport::new(3500, 1000, scale, font).unwrap();
            let frame = layout.prepare(s, &set, &mut v, false).unwrap();
            assert_eq!(frame.rows.len(), 6);
            assert!(frame.rows[3].row.cells.iter().any(|c| c.start > c.end));
            assert_eq!(frame.rows[2].row.cells.len(), 7);
            for r in &frame.rows {
                for c in &r.row.cells {
                    let at = Byte(r.start.0 + c.range.start);
                    assert!(s.boundary(at)?.is_some());
                    let (x, y) = frame.point(at).unwrap();
                    assert!(s.boundary(frame.hit(s, &v, x, y + 1.).unwrap())?.is_some());
                }
            }
            for caret in [Caret::Bar, Caret::Block, Caret::Underline] {
                let mut paint = Paint {
                    set: &set,
                    focus: true,
                    blink: true,
                    caret,
                    decorations: &[],
                    preedit: None,
                };
                let mut recording = Recording::default();
                frame.paint(&paint, &mut recording).unwrap();
                assert!(recording.rects.len() > 25 && recording.glyphs > 40);
                let before = recording.rects.len();
                recording.rects.clear();
                paint.blink = false;
                frame.paint(&paint, &mut recording).unwrap();
                assert_eq!(before, recording.rects.len() + 2);
            }
            let empty = &frame.rows[4];
            assert_eq!(frame.hit(s, &v, 205., empty.y + 1.).unwrap(), empty.start);
            assert_eq!(frame.hit(s, &v, 3400., 1.).unwrap(), frame.rows[0].end);
            assert_eq!(frame.hit(s, &v, -1., 1.), Err(Error::Range));
        }
    }
    assert_eq!(source, s.chunks().collect::<String>());
    Ok(())
}

#[test]
fn exact_edges_tabs_font_change_and_wrapping() -> Result<()> {
    let mut l = Layout::new().unwrap();
    let mut v = viewport();
    let b = TextBuffer::from_text("a\tb\nab\tc\n界\tc\n\n")?;
    let s = b.view();
    let set = SelectionSet::new(s, Byte(0))?;
    let f = l.prepare(s, &set, &mut v, false).unwrap();
    for r in &f.rows[..3] {
        for cell in &r.row.cells {
            if cell.end - cell.start < 1. {
                continue;
            }
            for (x, b) in [
                (cell.start + 0.1, cell.range.start),
                (cell.end - 0.1, cell.range.end),
            ] {
                assert_eq!(
                    f.hit(s, &v, x + f.origin(), r.y + 1.).unwrap(),
                    Byte(r.start.0 + b)
                )
            }
        }
    }
    let widths = |r: usize| f.rows[r].row.cells.last().unwrap().start;
    assert!((widths(0) - widths(1)).abs() < 1.);
    let same = l.prepare(s, &set, &mut v, false).unwrap();
    assert_eq!(same.misses, 0);
    assert!(Rc::ptr_eq(&same.rows[0].row, &f.rows[0].row));
    v.font.tabs = 8;
    v.font.family = "AXIOM absent face".into();
    let next = l.prepare(s, &set, &mut v, false).unwrap();
    assert!(next.misses > 0 && next.rows[0].row.cells[2].start > widths(0));
    assert_eq!(f.hit(s, &v, 2., 1.), Err(Error::Stale));
    let prose = "abc é abc abc abc abc";
    for wrap in [Wrap::Glyph, Wrap::WordOrGlyph] {
        let rows = l.shape(&v, prose, wrap, Some(48.)).unwrap();
        assert!(rows.len() > 1);
        for g in rows.iter().flat_map(|r| &r.glyphs) {
            assert!(prose.get(g.start..g.end).is_some())
        }
    }
    Ok(())
}

#[test]
fn stale_buffer_selection_and_analysis_never_mix() -> Result<()> {
    let mut l = Layout::new().unwrap();
    let mut v = viewport();
    let mut b = TextBuffer::from_text("abc")?;
    let old = b.snapshot();
    let set = SelectionSet::new(&old, Byte(0))?;
    let frame = l.prepare(&old, &set, &mut v, true).unwrap();
    b.insert(old.version(), Byte(0), "😃")?;
    assert!(matches!(
        l.prepare(b.view(), &set, &mut v, true),
        Err(Error::Stale)
    ));
    assert_eq!(frame.hit(b.view(), &v, 10., 1.), Err(Error::Stale));
    let deco = Decoration {
        range: b.view().boundary(Byte(0))?.unwrap()..b.view().boundary(Byte(4))?.unwrap(),
        color: [0; 4],
    };
    let p = Paint {
        set: &set,
        focus: true,
        blink: true,
        caret: Caret::Bar,
        decorations: &[deco],
        preedit: None,
    };
    assert_eq!(
        frame.paint(&p, &mut Recording::default()),
        Err(Error::Stale)
    );
    Ok(())
}

#[test]
fn fragmented_lines_reuse_their_shape_after_scroll() -> Result<()> {
    let text = "Әe\u{301}a".repeat(400);
    let b = TextBuffer::from_text(&format!("first\n{text}\n{text}\nlast"))?;
    let s = b.view();
    assert!(s.line(axiom_core::Line(1), false)?.chunks().count() > 1);
    let set = SelectionSet::new(s, Byte(0))?;
    let mut v = Viewport::new(500, 46, 1., Font::default()).unwrap();
    let mut l = Layout::new().unwrap();
    let first = l.prepare(s, &set, &mut v, false).unwrap();
    v.scroll(0., v.height_px() as f64, s.line_count());
    let next = l.prepare(s, &set, &mut v, false).unwrap();
    assert_eq!(next.misses, 0);
    assert!(Rc::ptr_eq(&first.rows[1].row, &next.rows[0].row));
    assert!(Rc::ptr_eq(&next.rows[0].row, &next.rows[1].row));
    assert_eq!(next.rows[1].row.cells.last().unwrap().range.end, text.len());
    Ok(())
}

#[test]
fn virtualization_refuses_partial_paragraphs() -> Result<()> {
    let mut v = viewport();
    let mut l = Layout::new().unwrap();
    let b = TextBuffer::from_text(&format!("{}\n{}", "界".repeat(50000), "a\n".repeat(100000)))?;
    let s = b.view();
    let set = SelectionSet::new(s, Byte(0))?;
    let f = l.prepare(s, &set, &mut v, true).unwrap();
    assert!(f.rows.len() < 20 && f.rows[0].limited);
    assert_eq!(f.hit(s, &v, 10., 1.), Err(Error::Limit));
    v.scroll(f64::MAX, f64::MAX, s.line_count());
    let end = l.prepare(s, &set, &mut v, false).unwrap();
    assert_eq!(end.rows.last().unwrap().end, s.end());
    assert!(end.misses <= 1);
    assert!(l.prepare(s, &set, &mut v, true).unwrap().rows[0].limited);
    Ok(())
}

#[test]
fn cjk_rtl_fallback_keeps_logical_graphemes() -> Result<()> {
    // Minimized from seed 110011 on macOS arm64.
    let mut layout = Layout::new().unwrap();
    let b = TextBuffer::from_text("資ع")?;
    let s = b.view();
    let set = SelectionSet::new(s, Byte(0))?;
    let mut v = Viewport::new(900, 180, 0.5, Font::default()).unwrap();
    let f = layout.prepare(s, &set, &mut v, true).unwrap();
    let cells = &f.rows[0].row.cells;
    assert_eq!(cells.len(), 2);
    assert_eq!(cells[0].range, 0..3);
    assert_eq!(cells[1].range, 3..5);
    assert!(cells[0].start < cells[0].end && cells[1].start > cells[1].end);
    for cell in cells {
        let x = f.origin() + cell.start * 0.75 + cell.end * 0.25;
        let hit = f.hit(s, &v, x, 1.).unwrap();
        assert!(s.boundary(hit)?.is_some());
        assert!(f.point(hit).is_some());
    }
    assert_eq!(s.chunks().collect::<String>(), "資ع");
    Ok(())
}

#[test]
fn seeded_unicode_hit_property() {
    let l = std::cell::RefCell::new(Layout::new().unwrap());
    let mut runner = TestRunner::new(Config {
        cases: 128,
        rng_seed: RngSeed::Fixed(110011),
        ..Config::default()
    });
    let strategy = (
        prop::collection::vec(
            prop_oneof![
                Just('a'),
                Just('\t'),
                Just('\u{301}'),
                Just('ع'),
                Just('資'),
                Just('👩'),
                Just('\u{200d}'),
                Just('ב'),
                Just('😀'),
                Just('ә')
            ],
            0..48,
        ),
        0u16..900,
        50u16..250,
    );
    runner
        .run(&strategy, |(chars, x, z)| {
            let source: String = chars.into_iter().collect();
            let b = TextBuffer::from_text(&source).unwrap();
            let s = b.view();
            let set = SelectionSet::new(s, Byte(0)).unwrap();
            let mut v = Viewport::new(900, 180, z as f32 / 100., Font::default()).unwrap();
            let frame = l.borrow_mut().prepare(s, &set, &mut v, true).unwrap();
            let at = frame.hit(s, &v, x as f32, 1.).unwrap();
            prop_assert!(s.boundary(at).unwrap().is_some());
            prop_assert!(frame.point(at).is_some());
            prop_assert_eq!(source, s.chunks().collect::<String>());
            Ok(())
        })
        .unwrap();
}

#[test]
fn invalid_metrics() {
    for z in [f32::NAN, f32::INFINITY, -1., 0., 10.] {
        assert!(Viewport::new(1, 1, z, Font::default()).is_err());
    }
    assert!(Viewport::new(0, 1, 1., Font::default()).is_err());
    assert!(
        Viewport::new(
            1,
            1,
            1.,
            Font {
                tabs: 0,
                ..Default::default()
            }
        )
        .is_err()
    );
}
