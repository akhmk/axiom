use super::{Arg, Budget, Call, Failure, History, Mode, Op, Session, registry::IDENT};
use crate::{
    Snapshot, TextBuffer,
    cursor::{Action, Collapse, Motion, Selection, SelectionSet},
};

impl Session<'_> {
    pub(super) fn perform(
        &mut self,
        b: &mut TextBuffer,
        op: Op,
        c: Call<'_>,
        budget: &Budget,
    ) -> Result<(bool, Option<History>), Failure> {
        use Op::*;
        match (op, c.arg) {
            (Enter, Arg::Mode(mode)) => {
                if mode == Mode::Conventional || self.mode() == mode || self.mode() == Mode::Command
                {
                    return Err(Failure::Transition);
                }
                if self.modes.len() >= 8 {
                    return Err(Failure::Limit);
                }
                self.modes.push(mode);
                return Ok((true, None));
            }
            (Exit, _) => {
                self.modes.pop().ok_or(Failure::Transition)?;
                return Ok((true, None));
            }
            _ => {}
        }
        let s = b.view();
        let mut next = self.view.clone();
        let repeated;
        let duplicates;
        let pieces;
        let action = match (op, c.arg) {
            (Move(m, extend), _) => {
                next.move_by(s, m, c.count, extend)?;
                None
            }
            (To(extend), Arg::Position(p)) => {
                next.move_by(s, Motion::To(p), 1, extend)?;
                None
            }
            (SelectWord, _) => {
                next.select_word(s, IDENT)?;
                None
            }
            (Lines, _) => {
                next.select_lines(s)?;
                None
            }
            (All, _) => {
                next.select_all(s)?;
                None
            }
            (Reverse, _) => {
                next.reverse();
                None
            }
            (CollapseTo, Arg::Edge(e)) => {
                next.collapse(e);
                None
            }
            (Clear, _) => {
                next.clear_secondary();
                None
            }
            (Add, Arg::At(at)) => {
                next.add(s, Selection::caret(at))?;
                None
            }
            (Remove, Arg::Id(id)) => {
                next.remove(id)?;
                None
            }
            (Primary, Arg::Id(id)) => {
                next.set_primary(id)?;
                None
            }
            (Find(mode), Arg::Text(text)) => {
                next.occurrences(
                    s,
                    text,
                    crate::cursor::Find {
                        wrap: true,
                        ..Default::default()
                    },
                    mode,
                )?;
                None
            }
            (Insert | Replace, Arg::Text(_)) | (Tab | Newline, _) => {
                let text = match c.arg {
                    Arg::Text(t) => t,
                    _ if matches!(op, Tab) => "\t",
                    _ => line_break(s, &next)?,
                };
                if c.count == 1 {
                    Some(Action::Replace(text))
                } else {
                    repeated = text.repeat(c.count);
                    Some(Action::Replace(&repeated))
                }
            }
            (Delete, _) => Some(Action::Delete),
            (Erase(Motion::Grapheme(dir)), _) if c.count == 1 => Some(Action::Erase(dir)),
            (Erase(Motion::Word(dir, policy)), _) if c.count == 1 => {
                Some(Action::EraseWord(dir, policy))
            }
            (Erase(m), _) => {
                if next
                    .cursors()
                    .iter()
                    .any(|x| !x.selection.range().is_empty())
                {
                    return Err(Failure::Unsupported);
                }
                next.move_by(s, m, c.count, true)?;
                Some(Action::Delete)
            }
            (DeleteLine, _) => {
                next.select_lines(s)?;
                Some(Action::Delete)
            }
            (Duplicate, _) => {
                // Insert only the copies. Avoid rewriting unchanged original ranges.
                let lines = next
                    .cursors()
                    .iter()
                    .all(|x| x.selection.range().is_empty());
                if lines {
                    next.select_lines(s)?
                } else if next
                    .cursors()
                    .iter()
                    .any(|x| x.selection.range().is_empty())
                {
                    return Err(Failure::Unsupported);
                }
                let mut total = 0usize;
                let mut copies = next
                    .cursors()
                    .iter()
                    .map(|x| {
                        let r = x.selection.range();
                        let prefix = if lines
                            && r.end == s.end()
                            && (r.is_empty() || s.position(r.end)?.column.0 != 0)
                        {
                            line_break(s, &next)?
                        } else {
                            ""
                        };
                        total += prefix.len() + (r.end.0 - r.start.0);
                        if total > 1 << 20 {
                            return Err(Failure::Limit);
                        }
                        let mut text = String::from(prefix);
                        text.extend(s.slice(r)?.chunks());
                        Ok(text)
                    })
                    .collect::<Result<Vec<_>, Failure>>()?;
                next.collapse(Collapse::End);
                // The final empty line and the preceding terminated line
                // can have the same insertion edge. Normalize their payload too.
                if next.cursors().len() < copies.len() {
                    let last = copies.pop().ok_or(Failure::Arguments)?;
                    copies.last_mut().ok_or(Failure::Arguments)?.push_str(&last);
                }
                duplicates = copies;
                pieces = duplicates.iter().map(String::as_str).collect::<Vec<_>>();
                Some(Action::Each(&pieces))
            }
            _ => return Err(Failure::Arguments),
        };
        let history = if let Some(action) = action {
            let plan = next.plan(s, action)?;
            budget.check()?;
            let original = b.snapshot();
            let delta = plan.apply(b, &mut next)?;
            (delta.after() != delta.before()).then(|| History {
                original,
                before: self.view.clone(),
                delta,
                after: next.clone(),
            })
        } else {
            budget.check()?;
            None
        };
        let changed = next != self.view;
        if changed {
            self.view = next
        }
        Ok((changed, history))
    }
}

// Follow the primary line ending. Fall back to its predecessor and finally LF.
fn line_break(s: &Snapshot, v: &SelectionSet) -> Result<&'static str, Failure> {
    let mut row = s.position(v.primary().selection.head.byte)?.line;
    if row.0 + 1 == s.line_count() && row.0 > 0 {
        row.0 -= 1
    }
    let terminator = s.line(row, true)?.len_bytes() - s.line(row, false)?.len_bytes();
    Ok(if terminator == 2 { "\r\n" } else { "\n" })
}
