//! View-local projection. All floating point coordinates below are physical pixels.
use axiom_core::{Byte, Line, Snapshot, Version, cursor::SelectionSet};
use cosmic_text::{
    Attrs, AttrsList, BufferLine, Family, FeatureTag, FontFeatures, FontSystem, LayoutGlyph,
    LineEnding, Shaping, Style, Weight, Wrap,
};
use std::{borrow::Cow, collections::HashMap, ops::Range, rc::Rc};
use unicode_segmentation::UnicodeSegmentation;

pub const MAX_SIDE: u32 = 8192;
const LINE_BYTES: usize = 4096;
const FRAME_BYTES: usize = 65536;
const MAX_ROWS: usize = 512;

#[derive(Clone, PartialEq)]
pub struct Font {
    pub family: String,
    pub size: f32,
    pub weight: u16,
    pub italic: bool,
    pub ligatures: bool,
    pub tabs: u16,
    pub leading: f32,
}
impl Default for Font {
    fn default() -> Self {
        Self {
            family: String::new(),
            size: 16.,
            weight: 400,
            italic: false,
            ligatures: false,
            tabs: 4,
            leading: 1.4,
        }
    }
}
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Error {
    Metrics,
    Stale,
    Range,
    Limit,
    Fonts,
    Shape,
}
type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, PartialEq)]
pub struct Viewport {
    pub width: u32,
    pub height: u32,
    pub scale: f32,
    pub font: Font,
    x: f32,
    first: usize,
    frac: f32,
}
impl Viewport {
    pub fn top(&self) -> f64 {
        self.first as f64 + self.frac as f64
    }
    pub fn left(&self) -> f32 {
        self.x
    }
    pub fn new(width: u32, height: u32, scale: f32, font: Font) -> Result<Self> {
        if !(1..=MAX_SIDE).contains(&width)
            || !(1..=MAX_SIDE).contains(&height)
            || !(0.5..=4.).contains(&scale)
            || !(8. ..=64.).contains(&font.size)
            || font.size * scale > 128.
            || !(1. ..=2.).contains(&font.leading)
            || !(1..=16).contains(&font.tabs)
            || !(1..=1000).contains(&font.weight)
            || font.family.len() > 128
        {
            return Err(Error::Metrics);
        }
        Ok(Self {
            width,
            height,
            scale,
            font,
            x: 0.,
            first: 0,
            frac: 0.,
        })
    }
    pub fn resize(&mut self, w: u32, h: u32, scale: f32, font: Font) -> Result<()> {
        let mut next = Self::new(w, h, scale, font)?;
        next.first = self.first;
        next.frac = self.frac;
        next.x = self.x * next.px() / self.px();
        *self = next;
        Ok(())
    }
    fn px(&self) -> f32 {
        self.font.size * self.scale
    }
    pub fn height_px(&self) -> f32 {
        (self.px() * self.font.leading).ceil()
    }
    pub fn margin(&self) -> f32 {
        (6. * self.scale).round()
    }
    fn span(&self) -> f64 {
        (self.height as f64 / self.height_px() as f64).max(1.)
    }
    pub fn scroll(&mut self, dx: f64, dy: f64, lines: usize) {
        if !dx.is_finite() || !dy.is_finite() {
            return;
        }
        let top = (self.first as f64 + self.frac as f64 + dy / self.height_px() as f64)
            .clamp(0., (lines as f64 - self.span()).max(0.));
        self.first = top.floor() as usize;
        self.frac = top.fract() as f32;
        self.x = (self.x as f64 + dx).clamp(0., 1e7) as f32;
    }
    pub fn follow(&mut self, s: &Snapshot, at: Byte) -> Result<()> {
        let line = s.position(at).map_err(|_| Error::Range)?.line.0 as f64;
        let top = self.first as f64 + self.frac as f64;
        let target = top.clamp(line + 1. - self.span(), line);
        self.scroll(0., (target - top) * self.height_px() as f64, s.line_count());
        Ok(())
    }
    fn visible(&self, lines: usize) -> Result<Range<usize>> {
        let n = (self.span() + self.frac as f64).ceil() as usize;
        if n > MAX_ROWS {
            return Err(Error::Limit);
        }
        Ok(self.first..(self.first + n).min(lines))
    }
}

#[derive(Clone, Debug)]
pub struct Cell {
    pub range: Range<usize>,
    pub start: f32,
    pub end: f32,
}
impl Cell {
    pub fn left(&self) -> f32 {
        self.start.min(self.end)
    }
    pub fn right(&self) -> f32 {
        self.start.max(self.end)
    }
}
pub struct Row {
    pub glyphs: Vec<LayoutGlyph>,
    pub cells: Vec<Cell>,
    pub baseline: f32,
    pub width: f32,
}
impl Row {
    fn build(text: &str, glyphs: Vec<LayoutGlyph>, baseline: f32, width: f32) -> Result<Self> {
        if !baseline.is_finite() || !(0. ..=1e7).contains(&width) || glyphs.len() > LINE_BYTES * 4 {
            return Err(Error::Shape);
        }
        // Intersect shaped byte clusters with editor graphemes. Subdivide a ligature
        // by legal stops and union all advances belonging to a single emoji.
        let mut edges: Vec<_> = text.grapheme_indices(true).map(|(i, _)| i).collect();
        edges.push(text.len());
        let mut spans = vec![None::<(f32, f32, bool)>; edges.len() - 1];
        let mut work = 0;
        for g in &glyphs {
            if g.start >= g.end
                || text.get(g.start..g.end).is_none()
                || ![g.x, g.y, g.w, g.x_offset, g.y_offset]
                    .into_iter()
                    .all(f32::is_finite)
            {
                return Err(Error::Shape);
            }
            let lo = edges.partition_point(|&i| i <= g.start) - 1;
            let hi = edges.partition_point(|&i| i < g.end);
            work += hi - lo;
            if work > FRAME_BYTES {
                return Err(Error::Limit);
            }
            let rtl = g.level.is_rtl();
            let step = g.w / (hi - lo) as f32;
            for (j, slot) in spans[lo..hi].iter_mut().enumerate() {
                let k = if rtl { hi - lo - 1 - j } else { j };
                let a = g.x + step * k as f32;
                let b = a + step;
                let (l, r, _) = slot.unwrap_or((a, b, rtl));
                *slot = Some((l.min(a).min(b), r.max(b).max(a), rtl));
            }
        }
        let mut last = 0.;
        let cells = spans
            .into_iter()
            .enumerate()
            .map(|(i, span)| {
                let (l, r, rtl) = span.unwrap_or((last, last, false));
                let (start, end) = if rtl { (r, l) } else { (l, r) };
                last = end;
                Cell {
                    range: edges[i]..edges[i + 1],
                    start,
                    end,
                }
            })
            .collect();
        Ok(Self {
            glyphs,
            cells,
            baseline,
            width,
        })
    }
    pub fn x(&self, local: usize) -> Option<f32> {
        let i = self.cells.partition_point(|c| c.range.start < local);
        if let Some(c) = self.cells.get(i) {
            return (c.range.start == local).then_some(c.start);
        }
        match self.cells.last() {
            Some(c) => (local == c.range.end).then_some(c.end),
            None => (local == 0).then_some(0.),
        }
    }
    pub(crate) fn nearest(&self, x: f32) -> usize {
        self.cells
            .iter()
            .flat_map(|c| [(c.start, c.range.start), (c.end, c.range.end)])
            .min_by(|a, b| (a.0 - x).abs().total_cmp(&(b.0 - x).abs()))
            .map_or(0, |p| p.1)
    }
}
pub struct Visible {
    pub start: Byte,
    pub end: Byte,
    pub y: f32,
    pub row: Rc<Row>,
    pub limited: bool,
}
pub struct Frame {
    pub version: Version,
    pub viewport: Viewport,
    pub rows: Vec<Visible>,
    pub misses: usize,
}
impl Frame {
    pub fn hit(&self, s: &Snapshot, v: &Viewport, x: f32, y: f32) -> Result<Byte> {
        if self.version != s.version() || &self.viewport != v {
            return Err(Error::Stale);
        }
        if !(0. ..v.width as f32).contains(&x) || !(0. ..v.height as f32).contains(&y) {
            return Err(Error::Range);
        }
        let item = self
            .rows
            .iter()
            .find(|r| y >= r.y && y < r.y + v.height_px())
            .ok_or(Error::Range)?;
        if item.limited {
            return Err(Error::Limit);
        }
        let at = Byte(item.start.0 + item.row.nearest(x - self.origin()));
        s.boundary(at)
            .ok()
            .flatten()
            .map(|b| b.byte())
            .ok_or(Error::Range)
    }
    pub fn origin(&self) -> f32 {
        self.viewport.margin() - self.viewport.x
    }
    pub fn point(&self, at: Byte) -> Option<(f32, f32)> {
        let r = self
            .rows
            .iter()
            .find(|r| !r.limited && r.start <= at && r.end >= at)?;
        Some((self.origin() + r.row.x(at.0 - r.start.0)?, r.y))
    }
}

pub struct Layout {
    pub fonts: FontSystem,
    key: Option<(Font, f32)>,
    family: Option<(String, bool)>,
    cache: HashMap<String, Rc<Row>>,
}
impl Layout {
    pub fn new() -> Result<Self> {
        let fonts = FontSystem::new();
        if fonts.db().faces().next().is_none() {
            return Err(Error::Fonts);
        }
        Ok(Self {
            fonts,
            key: None,
            family: None,
            cache: HashMap::new(),
        })
    }
    pub fn shape(
        &mut self,
        v: &Viewport,
        text: &str,
        wrap: Wrap,
        width: Option<f32>,
    ) -> Result<Vec<Row>> {
        if text.len() > LINE_BYTES || width.is_some_and(|w| !(1. ..=MAX_SIDE as f32).contains(&w)) {
            return Err(Error::Limit);
        }
        let f = &v.font;
        let mut features = FontFeatures::new();
        if !f.ligatures {
            for tag in [b"liga", b"calt", b"dlig"] {
                features.disable(FeatureTag::new(tag));
            }
        }
        if self
            .family
            .as_ref()
            .is_none_or(|(name, _)| *name != f.family)
        {
            let found = !f.family.is_empty()
                && self.fonts.db().faces().any(|face| {
                    face.families
                        .iter()
                        .any(|(name, _)| name.eq_ignore_ascii_case(&f.family))
                });
            self.family = Some((f.family.clone(), found));
        }
        let family = if !self.family.as_ref().is_some_and(|(_, found)| *found) {
            Family::Monospace
        } else {
            Family::Name(&f.family)
        };
        let attrs = Attrs::new()
            .family(family)
            .weight(Weight(f.weight))
            .style(if f.italic {
                Style::Italic
            } else {
                Style::Normal
            })
            .font_features(features);
        let mut line = BufferLine::new(
            text,
            LineEnding::None,
            AttrsList::new(&attrs),
            Shaping::Advanced,
        );
        // A broken fallback face can poison all subsequent advances (including
        // tab stops). Retry shaping from the original bytes, never patch x in
        // the finished row. Bound the number of retries even with bad fonts.
        for attempt in 0..=2 {
            let shaped = line.shape(&mut self.fonts, f.tabs);
            let bad = shaped
                .spans
                .iter()
                .flat_map(|span| &span.words)
                .flat_map(|word| &word.glyphs)
                .find(|g| {
                    ![
                        g.x_advance,
                        g.y_advance,
                        g.x_offset,
                        g.y_offset,
                        g.ascent,
                        g.descent,
                    ]
                    .into_iter()
                    .all(f32::is_finite)
                });
            let Some(g) = bad else { break };
            if attempt == 2 || self.fonts.db().faces().nth(1).is_none() {
                return Err(Error::Shape);
            }
            self.fonts.db_mut().remove_face(g.font_id);
            self.family = None;
            line.reset_shaping();
        }
        let lines = line.layout(&mut self.fonts, v.px(), width, wrap, None, f.tabs);
        lines
            .iter()
            .map(|l| {
                let baseline = ((v.height_px() + l.max_ascent - l.max_descent) * 0.5).round();
                Row::build(text, l.glyphs.clone(), baseline, l.w)
            })
            .collect()
    }
    pub fn prepare(
        &mut self,
        s: &Snapshot,
        set: &SelectionSet,
        v: &mut Viewport,
        follow: bool,
    ) -> Result<Frame> {
        if set.version() != s.version() {
            return Err(Error::Stale);
        }
        let at = set.primary().selection.head.byte;
        if follow {
            v.follow(s, at)?
        }
        v.scroll(0., 0., s.line_count());
        let key = (v.font.clone(), v.scale);
        if self.key.as_ref() != Some(&key) {
            self.cache.clear();
            self.key = Some(key)
        }
        let visible = v.visible(s.line_count())?;
        let mut next =
            HashMap::<String, Rc<Row>>::with_capacity(self.cache.len().min(visible.len()));
        let mut rows = Vec::with_capacity(visible.len());
        let mut misses = 0;
        let mut bytes = 0;
        let mut longest = 0f32;
        let mut glyphs = 0;
        for i in visible {
            let start = s.line_start(Line(i)).map_err(|_| Error::Range)?;
            let line = s.line(Line(i), false).map_err(|_| Error::Range)?;
            let n = line.len_bytes();
            let limited = n > LINE_BYTES || bytes + n > FRAME_BYTES;
            let text = if limited {
                Cow::Borrowed("[line exceeds layout budget]")
            } else {
                bytes += n;
                // Most visible lines are contiguous. Only join split rope slices.
                let first = line.chunks().next().unwrap_or_default();
                if first.len() == n {
                    Cow::Borrowed(first)
                } else {
                    Cow::Owned(line.to_string())
                }
            };
            let row = if let Some(row) = next.get(text.as_ref()) {
                row.clone()
            } else {
                // Move the key and shaped row across frames together.
                let (key, row) = if let Some(entry) = self.cache.remove_entry(text.as_ref()) {
                    entry
                } else {
                    misses += 1;
                    let row = self
                        .shape(v, &text, Wrap::None, None)?
                        .pop()
                        .ok_or(Error::Shape)?;
                    (text.into_owned(), Rc::new(row))
                };
                next.insert(key, row.clone());
                row
            };
            glyphs += row.glyphs.len();
            if glyphs > FRAME_BYTES * 2 {
                return Err(Error::Limit);
            }
            longest = longest.max(row.width);
            let y = (((i - v.first) as f32 - v.frac) * v.height_px()).round();
            rows.push(Visible {
                start,
                end: Byte(start.0 + n),
                y,
                row,
                limited,
            });
        }
        self.cache = next;
        let margin = v.margin();
        let width = (v.width as f32 - 2. * margin).max(1.);
        v.x = v.x.min((longest + 2. - width).max(0.));
        if follow {
            if let Some(r) = rows
                .iter()
                .find(|r| !r.limited && r.start <= at && r.end >= at)
            {
                let x = r.row.x(at.0 - r.start.0).ok_or(Error::Range)?;
                v.x = v.x.clamp((x + 2. - width).min(x).max(0.), x.max(0.));
            }
        }
        Ok(Frame {
            version: s.version(),
            viewport: v.clone(),
            rows,
            misses,
        })
    }
}
