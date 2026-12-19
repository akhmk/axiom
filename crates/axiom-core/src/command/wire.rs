//! Borrowed envelope after transport framing. No deserialization in local dispatch.
use super::{Arg, Call, Failure, Mode, Registry, Request, Schema, Session, Stamp};
use crate::{Byte, Line, Position, Scalar, cursor::Collapse};

/// Untrusted transport fields. The host pairs request IDs with original stamps.
pub struct Envelope<'a> {
    /// Caller correlation token, never a grant.
    pub request_id: u64,
    /// Strict UTF-8 command key.
    pub id: &'a [u8],
    /// Required schema major.
    pub major: u16,
    /// Optional count, default one.
    pub count: Option<u64>,
    /// Ordered fields, exactly as specified by the schema.
    pub fields: &'a [(&'a str, &'a [u8])],
}
fn utf8(bytes: &[u8]) -> Result<&str, Failure> {
    if bytes.len() > 1 << 20 {
        return Err(Failure::Limit);
    }
    std::str::from_utf8(bytes).map_err(|_| Failure::Arguments)
}
fn number(bytes: &[u8]) -> Result<usize, Failure> {
    if bytes.is_empty() || bytes.len() > 20 || !bytes.iter().all(u8::is_ascii_digit) {
        return Err(Failure::Arguments);
    }
    utf8(bytes)?.parse().map_err(|_| Failure::Limit)
}
impl Session<'_> {
    /// Resolve view-relative references against the original host ticket.
    /// The resulting request does not authorize execution.
    pub fn decode<'a>(&self, base: Stamp, e: Envelope<'a>) -> Result<Request<'a>, Failure> {
        if base != self.stamp {
            return Err(Failure::Stale);
        }
        if e.id.len() > 128 {
            return Err(Failure::Identifier);
        }
        let id = utf8(e.id)?;
        let def = Registry::lookup(self.registry, id)?;
        if e.major != super::Definition::MAJOR {
            return Err(Failure::Unsupported);
        }
        let count = usize::try_from(e.count.unwrap_or(1)).map_err(|_| Failure::Limit)?;
        let arg = match (def.schema(), e.fields) {
            (Schema::Empty, []) => Arg::None,
            (Schema::Text, [("text", b)]) => Arg::Text(utf8(b)?),
            (Schema::Byte, [("byte", b)]) => Arg::At(Byte(number(b)?)),
            (Schema::Position, [("line", l), ("scalar", s)]) => Arg::Position(Position {
                line: Line(number(l)?),
                column: Scalar(number(s)?),
            }),
            (Schema::Selection, [("index", i)]) => Arg::Id(
                self.view
                    .cursors()
                    .get(number(i)?)
                    .ok_or(Failure::Arguments)?
                    .id,
            ),
            (Schema::Edge, [("edge", v)]) => Arg::Edge(match *v {
                b"start" => Collapse::Start,
                b"end" => Collapse::End,
                b"anchor" => Collapse::Anchor,
                b"head" => Collapse::Head,
                _ => return Err(Failure::Arguments),
            }),
            (Schema::Mode, [("mode", v)]) => Arg::Mode(match *v {
                b"insert" => Mode::Insert,
                b"normal" => Mode::Normal,
                b"visual" => Mode::Visual,
                b"command" => Mode::Command,
                _ => return Err(Failure::Arguments),
            }),
            _ => return Err(Failure::Arguments),
        };
        def.validate(e.major, arg, count)?;
        Ok(Request {
            base,
            call: Call {
                id,
                major: e.major,
                arg,
                count,
            },
        })
    }
}
