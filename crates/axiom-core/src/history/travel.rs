use super::*;
impl Timeline<'_> {
    /// Undo the most recent group. No traversal command becomes a new edit.
    pub fn undo(&mut self, input: Input, budget: &Budget) -> Result<Outcome> {
        self.execute(input, Call::new("editor.history.undo"), budget)
    }
    /// Follow the preferred child, or report NoRedo.
    pub fn redo(&mut self, input: Input, budget: &Budget) -> Result<Outcome> {
        self.execute(input, Call::new("editor.history.redo"), budget)
    }
    /// Choose a direct child and move to it.
    pub fn redo_branch(
        &mut self,
        input: Input,
        target: NodeId,
        budget: &Budget,
    ) -> Result<Outcome> {
        if !self.vertex(self.current)?.children.contains(&target) {
            return Err(Fault::Branch);
        }
        self.navigate(input, target, budget)
    }
    // Parent identifiers strictly decrease, so the larger ID cannot be the LCA.
    fn path(&self, target: NodeId) -> Result<(Vec<NodeId>, Vec<NodeId>)> {
        self.vertex(target)?;
        let (mut a, mut b) = (self.current, target);
        let (mut up, mut down) = (Vec::new(), Vec::new());
        while a != b {
            if a > b {
                up.push(a);
                a = self.entry(a)?.parent
            } else {
                down.push(b);
                b = self.entry(b)?.parent
            }
        }
        down.reverse();
        Ok((up, down))
    }
    /// Navigate over the unique path in private. Check both command grants for
    /// a cross-branch jump. Return deltas in actual replay order.
    pub fn navigate(&mut self, input: Input, target: NodeId, budget: &Budget) -> Result<Outcome> {
        budget.check()?;
        let actor = self.view(input.view)?;
        let (up, down) = self.path(target)?;
        for (needed, id) in [
            (
                !up.is_empty() || target == self.current,
                "editor.history.undo",
            ),
            (!down.is_empty(), "editor.history.redo"),
        ] {
            if needed {
                actor.prepare(
                    self.snapshot(),
                    input.source,
                    Request {
                        base: input.base,
                        call: Call::new(id),
                    },
                )?;
            }
        }
        let mut trial = self.buffer.stage();
        let mut views = self.stages();
        let mut deltas = Vec::new();
        let mut choices = Vec::new();
        for (forward, ids) in [(false, up), (true, down)] {
            for id in ids {
                let e = self.entry(id)?;
                choices.push((e.parent, id));
                for i in 0..e.batches.len() {
                    budget.check()?;
                    let prior = trial.snapshot();
                    let step = &e.batches[if forward { i } else { e.batches.len() - 1 - i }];
                    let delta = step.replay(&mut trial, forward)?;
                    for (v, s) in &mut views {
                        if *v != e.meta.view {
                            s.remap(&prior, trial.view(), &delta)?
                        }
                    }
                    deltas.push(delta);
                }
                if let Some(s) = views.get_mut(&e.meta.view) {
                    s.restore_view(trial.view(), if forward { &e.after } else { &e.before })?;
                }
            }
        }
        budget.check()?;
        // The private graph is unchanged since path validation.
        for (parent, id) in choices {
            if let Some(v) = self.nodes.get_mut(&parent) {
                v.selected = Some(id)
            }
        }
        self.views = views;
        self.buffer = trial;
        self.current = target;
        self.boundary();
        Ok(self.outcome(deltas))
    }
    /// Acknowledged irreversible rebase. Discards ancestors of base and their
    /// other branches. Retains all descendants of base and the live document.
    pub fn prune(&mut self, base: NodeId) -> Result<()> {
        let (up, down) = self.path(base)?;
        if !down.is_empty() {
            return Err(Fault::Branch);
        }
        let mut trial = self.buffer.stage();
        for id in up {
            for batch in self.entry(id)?.batches.iter().rev() {
                batch.replay(&mut trial, false)?;
            }
        }
        let mut keep = BTreeSet::from([base]);
        for (&id, v) in self.nodes.range(base..) {
            if v.body.as_ref().is_some_and(|e| keep.contains(&e.parent)) {
                keep.insert(id);
            }
        }
        self.nodes.get_mut(&base).ok_or(Fault::Unknown)?.body = None;
        self.nodes.retain(|id, _| keep.contains(id));
        self.root = base;
        self.checkpoint = trial.snapshot();
        self.recount();
        Ok(())
    }
    fn recount(&mut self) {
        self.used = self
            .nodes
            .values()
            .filter_map(|v| v.body.as_deref())
            .map(Entry::cost)
            .sum();
        self.boundary()
    }
    /// Discard alternate children outside the active root-to-current path.
    /// Preserves the preferred redo chain.
    pub fn clear_alternatives(&mut self) -> Result<()> {
        let mut chain = self.path(self.root)?.0;
        chain.reverse();
        let mut at = self.current;
        while let Some(next) = self.vertex(at)?.selected {
            chain.push(next);
            at = next
        }
        let keep: BTreeSet<_> = chain.iter().copied().chain([self.root]).collect();
        self.nodes.retain(|id, v| {
            v.children.retain(|c| keep.contains(c));
            v.selected = v.children.first().copied();
            keep.contains(id)
        });
        self.recount();
        Ok(())
    }
    /// Forget undo and redo in memory, retaining the current root and high watermark.
    /// Explicitly erase both durable slots separately.
    pub fn clear(&mut self) {
        self.nodes = BTreeMap::from([(self.current, Vertex::default())]);
        self.root = self.current;
        self.checkpoint = self.buffer.snapshot();
        self.recount()
    }
    /// Expensive diagnostic or restore gate. Walk each edge twice with one
    /// trial buffer. No recursion and no retention of a root per branch.
    pub fn validate(&self) -> Result<()> {
        if self.nodes.len() > self.limits.groups + 1 || self.vertex(self.root)?.body.is_some() {
            return Err(Fault::Corrupt);
        }
        let mut trial = TextBuffer::from_root(&self.checkpoint);
        let mut stack = vec![(self.root, true)];
        let (mut visited, mut cost) = (0, 0);
        while let Some((id, enter)) = stack.pop() {
            let v = self.vertex(id)?;
            if !enter {
                let e = self.entry(id)?;
                for batch in e.batches.iter().rev() {
                    batch.replay(&mut trial, false)?;
                }
                continue;
            }
            visited += 1;
            if visited > self.nodes.len()
                || id.0 > self.high
                || v.selected.is_some_and(|n| !v.children.contains(&n))
                || v.selected.is_none() != v.children.is_empty()
            {
                return Err(Fault::Corrupt);
            }
            if let Some(e) = &v.body {
                if e.parent >= id
                    || e.meta.steps != e.batches.len()
                    || e.meta.steps == 0
                    || e.meta.steps > self.limits.steps
                    || e.meta.first > e.meta.last
                {
                    return Err(Fault::Corrupt);
                }
                cost += e.cost();
                e.before.restore(trial.view(), &e.before)?;
                for batch in &e.batches {
                    batch.replay(&mut trial, true)?;
                }
                e.after.restore(trial.view(), &e.after)?;
                stack.push((id, false))
            }
            if id == self.current && trial.view().text != self.snapshot().text {
                return Err(Fault::Conflict);
            }
            for &child in v.children.iter().rev() {
                if self.entry(child)?.parent != id {
                    return Err(Fault::Corrupt);
                }
                stack.push((child, true))
            }
        }
        self.vertex(self.current)?;
        if visited != self.nodes.len()
            || cost != self.used
            || cost > self.limits.bytes
            || trial.view().text != self.checkpoint.text
        {
            return Err(Fault::Corrupt);
        }
        Ok(())
    }
}
