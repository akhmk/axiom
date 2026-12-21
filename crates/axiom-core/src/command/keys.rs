//! Platform-independent shortcut resolution for host-normalized input.
use super::{Call, Definition, Failure, Mode, Registry, Session, Source, Stamp, Step};
use std::collections::BTreeMap;
/// One normalized input identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Key {
    /// Logical character.
    Logical(char),
    /// Portable USB usage, independent of layout.
    Physical(u16),
    /// Host-normalized named key such as an arrow.
    Named(u16),
}

/// Shift, Control, Alt and Meta occupy the low four bits respectively.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Stroke(pub Key, pub u8);
/// Ascending precedence within the same focus and mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    /// Core defaults.
    Builtin,
    /// Enabled extension defaults.
    Extension,
    /// Organization defaults.
    Organization,
    /// Permitted workspace mappings.
    Workspace,
    /// Local user overrides.
    User,
}

/// More specific focus and mode win before layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Scope {
    /// None applies to all controls.
    pub focus: Option<u64>,
    /// None applies across modes.
    pub mode: Option<Mode>,
    /// Configuration source.
    pub layer: Layer,
}
/// Current routing context, including the policy and view generation.
#[derive(Clone, Copy)]
pub struct Context<'a> {
    /// Focused control.
    pub focus: u64,
    /// Borrow current state only during resolution. No borrow survives a chord.
    pub session: &'a Session<'a>,
}
impl Context<'_> {
    fn identity(self) -> (u64, Stamp) {
        (self.focus, self.session.stamp())
    }
}
/// One transition. Submit a match to normal command authorization.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resolution {
    /// No match.
    Miss,
    /// Prefix only.
    Pending,
    /// Exact and longer matches.
    Ambiguous,
    /// Winning exact command.
    Match(Step),
    /// Pending sequence discarded.
    Cancelled,
}

/// Build before starting a resolver. Maximum 4,096 shortcuts, four strokes each.
#[derive(Default)]
pub struct Bindings(BTreeMap<Vec<Stroke>, BTreeMap<Scope, Binding>>, usize);
struct Binding {
    definition: &'static Definition,
    count: usize,
}
impl Bindings {
    /// Bind an argument-free command. Equal-rank conflicts leave the map intact.
    pub fn bind(
        &mut self,
        registry: &Registry,
        keys: &[Stroke],
        scope: Scope,
        call: Call<'_>,
    ) -> Result<(), Failure> {
        if keys.is_empty() || keys.len() > 4 || keys.iter().any(|s| s.1 > 15) {
            return Err(Failure::Arguments);
        }
        let d = registry.lookup(call.id)?;
        if matches!(scope.layer, Layer::Workspace | Layer::Extension)
            && d.effect() != super::Effect::View
        {
            return Err(Failure::Denied);
        }
        d.validate(call.major, call.arg, call.count)?;
        if !matches!(call.arg, super::Arg::None) {
            return Err(Failure::Unsupported);
        }
        if self.1 >= 4096 {
            return Err(Failure::Limit);
        }
        let entry = self.0.entry(keys.to_vec()).or_default();
        if entry.contains_key(&scope) {
            return Err(Failure::Conflict);
        }
        entry.insert(
            scope,
            Binding {
                definition: d,
                count: call.count,
            },
        );
        self.1 += 1;
        Ok(())
    }
    /// Create one resolver per input stream with injected monotonic milliseconds.
    pub fn resolver(&self, timeout_ms: u64) -> Result<Resolver<'_>, Failure> {
        if !(1..=60_000).contains(&timeout_ms) {
            return Err(Failure::Limit);
        }
        Ok(Resolver {
            map: self,
            timeout_ms,
            path: Vec::with_capacity(4),
            pending: None,
        })
    }
}
/// Per-input-stream chord state.
pub struct Resolver<'a> {
    map: &'a Bindings,
    timeout_ms: u64,
    path: Vec<Stroke>,
    pending: Option<((u64, Stamp), u64, Option<Step>)>,
}
impl Resolver<'_> {
    /// Escape, IME takeover or focus loss.
    pub fn cancel(&mut self) -> Resolution {
        self.pending = None;
        self.path.clear();
        Resolution::Cancelled
    }
    /// Poll before delivering each key. Submit any shorter match first.
    pub fn tick(&mut self, c: Context<'_>, now: u64) -> Option<Resolution> {
        let (old, until, exact) = self.pending?;
        if old != c.identity() {
            return Some(self.cancel());
        }
        if now < until {
            return None;
        }
        self.cancel();
        Some(exact.map_or(Resolution::Cancelled, Resolution::Match))
    }
    /// The host passes reserved, composing or ordinary text input as protected.
    /// If a pending timer has expired, poll it first and retry this input.
    pub fn press(
        &mut self,
        c: Context<'_>,
        key: Stroke,
        now: u64,
        protected: bool,
    ) -> Result<Resolution, Failure> {
        if protected {
            self.cancel();
            return Ok(Resolution::Miss);
        }
        if let Some((old, until, _)) = self.pending {
            if old != c.identity() {
                self.cancel();
            } else if now >= until {
                return Err(Failure::Timeout);
            }
        }
        let until = now.checked_add(self.timeout_ms).ok_or(Failure::Limit)?;
        self.path.push(key);
        let mut exact = None;
        let mut longer = false;
        for (path, choices) in self.map.0.range::<[Stroke], _>((
            std::ops::Bound::Included(self.path.as_slice()),
            std::ops::Bound::Unbounded,
        )) {
            if !path.starts_with(&self.path) {
                break;
            }
            if let Some((_, binding)) = choices.iter().rev().find(|(s, b)| {
                s.focus.is_none_or(|x| x == c.focus)
                    && s.mode.is_none_or(|m| m == c.session.mode())
                    && c.session
                        .availability(Source::Keyboard, b.definition)
                        .is_ok()
            }) {
                if path == &self.path {
                    exact = Some(Step {
                        id: binding.definition.id,
                        count: binding.count,
                    })
                } else {
                    longer = true;
                    break;
                }
            }
        }
        if longer {
            self.pending = Some((c.identity(), until, exact));
            Ok(if exact.is_some() {
                Resolution::Ambiguous
            } else {
                Resolution::Pending
            })
        } else {
            self.cancel();
            Ok(exact.map_or(Resolution::Miss, Resolution::Match))
        }
    }
}
