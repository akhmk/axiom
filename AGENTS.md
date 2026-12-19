# Engineering instructions for AXIOM

## Before work

- Read [progress](PROGRESS.md), [roadmap](ROADMAP.md), [PRD](docs/product/PRD.md) and the nearest applicable instructions. Verify the active phase and its exit criteria. Phase 01 ends at review. Do not start Phase 02 or production work until the owner authorizes it.
- Inspect Git status, diff, branch, upstream and relevant files. Preserve existing user changes, untracked files, settings and [license](LICENSE). Never reset, clean, overwrite unrelated work, rewrite published history or force-push. Stage explicit paths and review the staged diff. Confirm the intended repository before publishing. No secrets, personal paths or private data in commits.
- Work on one testable milestone. State the invariant, failing scenario and acceptance test before implementation. Avoid opportunistic dependencies, broad rewrites and unrelated formatting.

## Architecture and safety

- Keep a native Rust-first, local-first core. No mandatory sign-in, cloud, AI, paid service or browser runtime. Keyboard, pointer and accessibility actions share commands. Preserve plain files and offline language, test and debugging workflows.
- Before a consequential dependency or boundary decision, record the problem, alternatives, evidence, costs, security, accessibility, migration and reversal plan. Keep UI types out of document state. Tag asynchronous results with snapshot versions. Bound queues, I/O, worker lifetime and retained history. Never block input on analysis.
- Preserve bytes, line endings, composition and undo semantics. Use explicit coordinate units. Reject stale plans. Route multi-file changes through review, revision checks and recovery as described in [prior art](docs/research/PRIOR_ART.md). No blanket filesystem atomicity claims.
- Treat workspaces, extensions, tools and model output as untrusted. Do not execute project hooks on open. Require explicit authority for spawning, sensitive reads, writes, network and credential access. Fail closed for optional execution when enforcement is unavailable. No silent uploads, logging of source, secrets or prompts, or live writes from agents.
- Prefer safe Rust. Justify any unsafe boundary with documented invariants, a safe alternative analysis, review and targeted tests. Audit dependency origin, compatibility, license and update cost. Never weaken certificate or signature checks for convenience.

## Verification and handoff

- For documentation, verify relative paths, source IDs, dates, status claims, table shape and consistency. Distinguish vendor evidence, historical reports, local observations and hypotheses. Record unresolved evidence. Keep English repository documents concise.
- Once a Rust workspace exists, run formatting checks, Clippy on supported targets, unit, integration and documentation tests with locked dependencies where applicable. Start with focused tests and run the affected suite. Include seeded differential, Unicode, property, cancellation, fault and recovery tests for relevant changes. Use disposable fixtures only. Preserve failing seeds.
- Exercise supported platform and assistive paths after interaction changes. Use [performance protocol](docs/engineering/PERFORMANCE_STRATEGY.md) for hot paths. Report hardware, versions, distributions and failed runs. Investigate reproducible regressions over 5%. Never infer a speedup from implementation language.
- Update PRD, decisions, risk register and roadmap when contracts change. Update progress with work completed, commands run, untested scope, assumptions and next authorized step. Report blockers honestly. Never mark a gate passed on a test that was skipped.
