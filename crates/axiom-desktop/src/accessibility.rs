//! Local, demand-driven text projection for the current editor viewport.
//! Never join across missing rows or report a clipped selection as complete.
use crate::{
    layout::{Frame, Visible},
    ui::{Act, Shell, State, node_id},
};
use accesskit::{Node, NodeId, Rect, Role, TextDirection, TextPosition, TextSelection, TreeUpdate};
use axiom_core::{Byte, Line, Snapshot, cursor::SelectionSet};
use unicode_segmentation::UnicodeSegmentation;

impl Shell {
    pub fn accessible(
        &self,
        state: &State,
        frame: &Frame,
        s: &Snapshot,
        set: &SelectionSet,
    ) -> TreeUpdate {
        let mut tree = self.tree(state);
        if state.overlay.is_some()
            || self.presented_overlay.is_some()
            || state.welcome
            || state.gallery
            || frame.version != s.version()
            || set.version() != s.version()
        {
            return tree;
        }
        let Some((_, editor)) = tree
            .nodes
            .iter_mut()
            .find(|(id, n)| *id == node_id(Act::Editor) && !n.is_disabled())
        else {
            return tree;
        };
        let mut runs = Vec::with_capacity(frame.rows.len());
        let first = frame.viewport.top().floor() as usize;
        let mut anchor = None;
        let mut focus = None;
        let selection = set.primary().selection;
        for (i, visible) in frame.rows.iter().enumerate() {
            let line = first + i;
            // Above controls (10..) and virtual rows (1000..101000).
            let id = NodeId(1_000_000 + line as u64);
            let Some(run) = self.text_run(frame, visible, s, Line(line)) else {
                return tree;
            };
            let position = |at: Byte| {
                if at < visible.start || at > visible.end {
                    return None;
                }
                let offset = at.0 - visible.start.0;
                let character_index = visible.row.cells.partition_point(|c| c.range.end <= offset);
                (offset == visible.end.0 - visible.start.0
                    || visible.row.cells.get(character_index)?.range.start == offset)
                    .then_some(TextPosition {
                        node: id,
                        character_index,
                    })
            };
            anchor = anchor.or_else(|| position(selection.anchor.byte));
            focus = focus.or_else(|| position(selection.head.byte));
            runs.push((id, run));
        }
        for (id, _) in &runs {
            editor.push_child(*id)
        }
        if let (Some(anchor), Some(focus)) = (anchor, focus) {
            editor.set_text_selection(TextSelection { anchor, focus });
        }
        tree.nodes.extend(runs);
        tree
    }

    fn text_run(&self, frame: &Frame, visible: &Visible, s: &Snapshot, line: Line) -> Option<Node> {
        if visible.limited {
            return None;
        }
        let text = s.line(line, true).ok()?.to_string();
        let row = &visible.row;
        let mut lengths = row
            .cells
            .iter()
            .map(|c| u8::try_from(c.range.len()).ok())
            .collect::<Option<Vec<_>>>()?;
        let ending = text.len().checked_sub(visible.end.0 - visible.start.0)?;
        if ending > 0 {
            lengths.push(u8::try_from(ending).ok()?)
        }
        let mut run = Node::new(Role::TextRun);
        let mut words = Vec::new();
        let mut consumed = 0;
        let mut index = 0;
        let mut bytes = 0;
        for word in text.split_word_bounds() {
            bytes += word.len();
            let mut n = 0;
            while consumed < bytes {
                consumed += usize::from(*lengths.get(index)?);
                index += 1;
                n += 1;
            }
            while n > 0 {
                let step = n.min(255);
                words.push(step as u8);
                n -= step;
            }
        }
        let x = self.editor.0 + frame.origin();
        let y = self.editor.1 + visible.y;
        run.set_bounds(Rect {
            x0: x.into(),
            y0: y.into(),
            x1: (x + row.width.max(1.)).into(),
            y1: (y + frame.viewport.height_px()).into(),
        });
        // A single direction would give incorrect hit locations in mixed bidi runs.
        if row.cells.iter().all(|c| c.start <= c.end)
            && row.cells.windows(2).all(|w| w[0].start <= w[1].start)
        {
            let mut positions: Vec<_> = row.cells.iter().map(|c| c.start).collect();
            let mut widths: Vec<_> = row.cells.iter().map(|c| c.end - c.start).collect();
            if ending > 0 {
                positions.push(row.width);
                widths.push(0.)
            }
            run.set_text_direction(TextDirection::LeftToRight);
            run.set_character_positions(positions);
            run.set_character_widths(widths);
        }
        run.set_value(text);
        run.set_character_lengths(lengths);
        run.set_word_lengths(words);
        Some(run)
    }
}
