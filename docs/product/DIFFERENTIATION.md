# Five hypotheses and their disproof tests

Proposals only. Letter codes match [prior art and guarantees](../research/PRIOR_ART.md). No exclusivity asserted. Test one vertical workflow before broadening scope.

## Reference task

A Rust library changes a public function used by two crates. Another module has an identically named function. One caller has an unsaved fix and a generated caller is unresolved. A teammate changes a second file during review. The developer must update only verified uses, see affected tests and keep the unrelated edits. A later optional agent should face the same constraints.

### A • Distinguish the object from the action

Proposed grammar is **object → relation → scope → filter → action → review**. Select a function, follow resolved references, restrict to this workspace, exclude generated files, rename and preview. A keyboard sequence, expandable pointer menu and accessible command form must produce the same plan. Show candidate counts after each step. Let users save a parameterized macro and rebind its symbol on replay. A changed count requires new confirmation. Text mode remains available.

Feasible with syntax queries plus a Rust resolver, harder for public API and macro expansions. Risk is false confidence or an intimidating grammar. On 100 curated cases require identical plans across inputs, zero homonym changes, explicit abstention on every ambiguous case and at least 90% completion of resolvable cases. With 12 maintainers using counterbalanced matched tasks after equal training, target 20% lower paired median time including verification against configured incumbent and no higher failure rate. Publish distribution and learning effects. A pilot cannot establish market superiority.

### B • One review and recovery model

Show before, unsaved draft and proposed result separately. Accept dependency groups, revalidate and publish a single buffer generation. If the teammate wrote during review, invalidate approval and show a rebase. Provide explicit disk save and guarded inverse. Existing workspace edits and checkpoints make simple undo a weak differentiator.

Medium feasibility in memory, high filesystem risk. Fault every journal transition, partial replacement and concurrent write point across supported filesystems. Require zero silent draft loss, no auto-overwrite of detected third states, consistent buffer reads and repeatable recovery or explicit conflict in 1,000 generated schedules per OS. Target half the median manual recovery time of a plain diff plus Git workflow on ten matched incidents.

### C • Show why a change matters before accepting

Display a staged dependency delta, shortest violating path, exact and possible callers, related tests and missing evidence. Link each edge to its evidence. Language-independent rules run over language-specific edges. Dynamic dispatch and build variability constrain coverage.

Medium feasibility for one locked Rust configuration. Require incremental and full results to agree after 1,000 mutations, 100% detection of seeded forbidden static imports, at least 95% precision and 90% recall for labeled direct calls and test relations separately. Count abstentions against recall. Show stale state immediately and refresh within [budgets](../engineering/PERFORMANCE_STRATEGY.md). Reject if explanation time exceeds manual traversal on the matched task.

### D • Interchangeable, constrained agents

A user may run the same task manually, through an external ACP agent or via a local provider. Review one normalized proposal per run with provenance, tests, disclosed context and a cost ceiling. Different models need not generate identical edits. Provider adapters never own commit authority.

Medium protocol feasibility, high containment risk. Replay two ACP implementations and one local adapter with a mock MCP service. Run two overlapping tasks. Require zero live writes before acceptance, zero denied disclosures across 100 negative fixtures, complete decision records, bounded cancellation within two seconds for local supervised processes and rejection of stale proposals. With AI disabled require zero spawned AI helpers and zero provider traffic. Suspend support where the OS cannot enforce required isolation.

### E • Manage machines without collecting source

Policy author signs an offline bundle, operator stages an update, developer inspects a denial, auditor replays the decision. No project content is required centrally. Feasibility is high for local rule evaluation, lower for disconnected revocation, support and proof of runtime coverage.

Pass the [enterprise pilot](../research/ENTERPRISE_ANALYSIS.md) including identical 100-case decisions across OS families, zero seeded source markers in export, safe 30-day simulated outage and 20% less median administration time. If pilots only value hosted inference, defer management investment and preserve the offline product contract.

**Sequencing.** Validate A and B first as a combined user benefit. C depends on accurate identity. D depends on enforceable B. E depends on reproducible controls across every path. No later feature compensates for data loss or inaccessible core workflows.
