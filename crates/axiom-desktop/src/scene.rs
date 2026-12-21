//! Painter order and semantic range projection. No GPU objects or mutable editor state.
use crate::layout::{Error, Frame, Row};
use axiom_core::{Boundary, Byte, cursor::SelectionSet};
use cosmic_text::PhysicalGlyph;
use std::ops::Range;

pub type Color = [u8; 4];
pub const INK: Color = crate::tokens::TEXT;
#[derive(Default, Copy, Clone)]
pub enum Caret {
    #[default]
    Bar,
    Block,
    Underline,
}
pub struct Decoration {
    pub range: Range<Boundary>,
    pub color: Color,
}
pub struct Paint<'a> {
    pub set: &'a SelectionSet,
    pub focus: bool,
    pub blink: bool,
    pub caret: Caret,
    pub decorations: &'a [Decoration],
    pub preedit: Option<&'a Row>,
}
pub trait Canvas {
    fn rect(&mut self, bounds: [f32; 4], rgba: Color);
    fn glyph(&mut self, glyph: PhysicalGlyph);
}
fn text(c: &mut impl Canvas, row: &Row, x: f32, y: f32, width: f32) {
    for glyph in &row.glyphs {
        if glyph.x + x + glyph.w < -glyph.font_size || glyph.x + x > width + glyph.font_size {
            continue;
        }
        c.glyph(glyph.physical((x, y + row.baseline), 1.));
    }
}
impl Frame {
    pub fn paint(&self, p: &Paint<'_>, c: &mut impl Canvas) -> Result<(), Error> {
        if self.version != p.set.version()
            || p.decorations.iter().any(|d| {
                d.range.start.version() != self.version
                    || d.range.end.version() != self.version
                    || d.range.start.byte() > d.range.end.byte()
            })
        {
            return Err(Error::Stale);
        }
        if p.decorations.len() > 256 {
            return Err(Error::Limit);
        }
        let h = self.viewport.height_px();
        let w = self.viewport.width as f32;
        let x = self.origin();
        let cursors = p.set.cursors();
        let primary = p.set.primary();
        let thickness = self.viewport.scale.ceil();
        if p.focus {
            c.rect(
                [0., 0., thickness, self.viewport.height as f32],
                crate::tokens::FOCUS,
            )
        }
        for r in &self.rows {
            let y = r.y;
            if r.limited {
                text(c, &r.row, self.viewport.margin(), y, w);
                continue;
            }
            let first = cursors.partition_point(|a| a.selection.range().end < r.start);
            let last = cursors.partition_point(|a| a.selection.range().start <= r.end);
            let visible = &cursors[first..last];
            let fill = |c: &mut dyn Canvas, range: Range<Byte>, color, underline: bool| {
                if range.start >= range.end || range.start > r.end || range.end < r.start {
                    return;
                }
                let top = if underline { y + h - thickness } else { y };
                let height = if underline { thickness } else { h };
                let cells = &r.row.cells;
                let i = cells.partition_point(|a| a.range.end + r.start.0 <= range.start.0);
                for cell in &cells[i..] {
                    if cell.range.start + r.start.0 >= range.end.0 {
                        break;
                    }
                    let a = (x + cell.left()).round();
                    let b = (x + cell.right()).round();
                    c.rect([a, top, b - a, height], color);
                }
                if range.end > r.end {
                    if let Some(edge) = r.row.x(r.end.0 - r.start.0) {
                        c.rect([x + edge, top, h * 0.35, height], color);
                    }
                }
            };
            for cursor in visible {
                fill(
                    c,
                    cursor.selection.range(),
                    if p.focus {
                        crate::tokens::SELECT
                    } else {
                        crate::tokens::INACTIVE
                    },
                    false,
                )
            }
            for d in p.decorations {
                fill(c, d.range.start.byte()..d.range.end.byte(), d.color, true)
            }
            text(c, &r.row, x, y, w);
            if p.focus && p.blink {
                for cursor in visible {
                    let at = cursor.selection.head.byte;
                    if at < r.start || at > r.end {
                        continue;
                    }
                    let i = at.0 - r.start.0;
                    let Some(edge) = r.row.x(i) else {
                        return Err(Error::Range);
                    };
                    let (a, b) = r
                        .row
                        .cells
                        .binary_search_by_key(&i, |cell| cell.range.start)
                        .ok()
                        .map(|j| {
                            let cell = &r.row.cells[j];
                            (cell.left(), cell.right())
                        })
                        .unwrap_or((edge, edge + h * 0.45));
                    let mut color = if cursor.id == primary.id {
                        [255, 255, 255, 255]
                    } else {
                        [249, 192, 93, 255]
                    };
                    let rect = match p.caret {
                        Caret::Bar => [(x + edge).round(), y, thickness, h],
                        Caret::Block => {
                            color[3] = 100;
                            [x + a, y, (b - a).max(thickness), h]
                        }
                        Caret::Underline => {
                            [x + a, y + h - thickness, (b - a).max(thickness), thickness]
                        }
                    };
                    c.rect(rect, color);
                }
            }
        }
        if let (Some(row), Some((a, y))) = (p.preedit, self.point(primary.selection.head.byte)) {
            c.rect([a, y, row.width, h], [35, 45, 58, 255]);
            text(c, row, a, y, w);
            c.rect([a, y + h - thickness, row.width, thickness], INK);
        }
        Ok(())
    }
}
