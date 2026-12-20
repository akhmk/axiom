//! Bounded non-recursive command sequences.
use super::{Budget, Call, Definition, Failure, Receipt, Registry, Request, Session, Source};
use crate::TextBuffer;

/// Validated parameter-free command plus count. Cannot encode macros or secrets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    /// Stable command id.
    pub id: &'static str,
    /// Positive repetition count.
    pub count: usize,
}
impl Step {
    /// Convert a resolved key or stored step to an ordinary schema-one call.
    pub fn call(self) -> Call<'static> {
        Call {
            count: self.count,
            ..Call::new(self.id)
        }
    }
}
/// Import uses the same schema, limits and allowlist as recording.
pub struct Macro(Vec<Step>);
impl Macro {
    /// Parse untrusted structured calls. Nested macro references are forbidden.
    pub fn import(r: &Registry, calls: &[Call<'_>]) -> Result<Self, Failure> {
        if calls.is_empty() {
            return Err(Failure::Arguments);
        }
        if calls.len() > 256 {
            return Err(Failure::Limit);
        }
        let mut steps = Vec::with_capacity(calls.len());
        let mut left = 10_000usize;
        for c in calls {
            left = left.checked_sub(c.count).ok_or(Failure::Limit)?;
            if c.id == "macro.play" {
                return Err(Failure::Recursion);
            }
            let d = r.lookup(c.id)?;
            d.validate(c.major, c.arg, c.count)?;
            if !d.recordable() {
                return Err(Failure::Denied);
            }
            steps.push(Step {
                id: d.id,
                count: c.count,
            });
        }
        Ok(Self(steps))
    }
    /// Discover the captured commands.
    pub fn steps(&self) -> &[Step] {
        &self.0
    }
}
/// Outcome of ordered, stop-on-error execution. Previous commits stand.
#[derive(Debug, PartialEq, Eq)]
pub struct Sequence {
    /// Number of successful steps, including no-ops.
    pub completed: usize,
    /// First error, if any.
    pub failure: Option<Failure>,
}
/// Last execution identities. No raw payload, key data or snapshot retained.
#[derive(Clone, Default)]
pub struct State {
    /// Last admitted attempt.
    pub attempted: Option<&'static str>,
    /// Last completed command.
    pub succeeded: Option<&'static str>,
    /// Last document mutation.
    pub modified: Option<&'static str>,
    /// Last eligible effective action.
    pub repeatable: Option<Step>,
    recording: Option<Vec<Step>>,
}
impl State {
    pub(super) fn start(
        &mut self,
        d: &Definition,
        count: usize,
        playback: bool,
    ) -> Result<Option<Step>, Failure> {
        self.attempted = Some(d.id);
        if playback && self.recording.is_some() {
            return Err(Failure::Recursion);
        }
        if self.recording.is_some() {
            if !d.recordable() {
                return Err(Failure::Denied);
            }
            if self.recording.as_ref().is_some_and(|v| {
                v.len() >= 256 || v.iter().map(|s| s.count).sum::<usize>() + count > 10_000
            }) {
                return Err(Failure::Limit);
            }
        }
        Ok(d.recordable().then_some(Step { id: d.id, count }))
    }
    pub(super) fn success(
        &mut self,
        d: &Definition,
        step: Option<Step>,
        changed: bool,
        edited: bool,
        playback: bool,
    ) {
        self.succeeded = Some(d.id);
        if edited {
            self.modified = Some(d.id)
        }
        if let Some(step) = step {
            if changed && !playback {
                self.repeatable = Some(step)
            }
            if let Some(v) = &mut self.recording {
                v.push(step)
            }
        }
    }
}
impl Session<'_> {
    /// Inspect the bounded replay metadata.
    pub fn last(&self) -> &State {
        &self.replay
    }
    /// Start recording approved, argument-free invocations.
    pub fn record(&mut self) -> Result<(), Failure> {
        if self.replay.recording.is_some() {
            return Err(Failure::Recursion);
        }
        self.replay.recording = Some(Vec::new());
        Ok(())
    }
    /// Finish a recording.
    pub fn stop(&mut self) -> Result<Macro, Failure> {
        let steps = self.replay.recording.take().ok_or(Failure::Unavailable)?;
        if steps.is_empty() {
            return Err(Failure::Unavailable);
        }
        Ok(Macro(steps))
    }
    /// Re-resolve at current positions and check current grants.
    pub fn repeat(
        &mut self,
        b: &mut TextBuffer,
        source: Source,
        budget: &Budget,
    ) -> Result<Receipt, Failure> {
        let step = self.replay.repeatable.ok_or(Failure::Unavailable)?;
        self.dispatch(b, source, step.call(), budget)
    }
    /// Execute relative steps in order. No nested composition. For atomic work
    /// only one checked command (including operator plus motion) is supported.
    pub fn sequence(
        &mut self,
        b: &mut TextBuffer,
        source: Source,
        calls: &[Call<'_>],
        atomic: bool,
        budget: &Budget,
        emit: impl FnMut(Receipt),
    ) -> Sequence {
        if atomic && calls.len() != 1 {
            return Sequence {
                completed: 0,
                failure: Some(Failure::Unsupported),
            };
        }
        self.series(b, source, calls.iter().copied(), false, budget, emit)
    }
    /// Play a validated recording. Each step re-enters normal admission.
    pub fn play(
        &mut self,
        b: &mut TextBuffer,
        source: Source,
        m: &Macro,
        budget: &Budget,
        emit: impl FnMut(Receipt),
    ) -> Sequence {
        self.series(b, source, m.0.iter().map(|s| s.call()), true, budget, emit)
    }
    fn series<'a>(
        &mut self,
        b: &mut TextBuffer,
        source: Source,
        steps: impl ExactSizeIterator<Item = Call<'a>>,
        playback: bool,
        budget: &Budget,
        mut emit: impl FnMut(Receipt),
    ) -> Sequence {
        let mut result = Sequence {
            completed: 0,
            failure: None,
        };
        if steps.len() > 256 {
            result.failure = Some(Failure::Limit);
            return result;
        }
        let mut left = 10_000usize;
        let initial = self.stamp;
        for call in steps {
            let step = (|| {
                // Never reinterpret coordinates captured before an earlier step.
                if initial != self.stamp
                    && matches!(
                        call.arg,
                        super::Arg::At(_) | super::Arg::Id(_) | super::Arg::Position(_)
                    )
                {
                    return Err(Failure::Stale);
                }
                left = left.checked_sub(call.count).ok_or(Failure::Limit)?;
                let plan = self.prepare(
                    b.view(),
                    source,
                    Request {
                        base: self.stamp,
                        call,
                    },
                )?;
                self.run(b, plan, budget, playback)
            })();
            match step {
                Ok(event) => {
                    result.completed += 1;
                    emit(event)
                }
                Err(f) => {
                    result.failure = Some(f);
                    break;
                }
            }
        }
        result
    }
}
