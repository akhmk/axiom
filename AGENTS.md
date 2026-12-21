# Engineering instructions for AXIOM

## Before work

- Read [progress](PROGRESS.md), [roadmap](ROADMAP.md), [architecture](ARCHITECTURE.md), relevant [decisions](docs/adr/README.md), [PRD](docs/product/PRD.md) and the nearest applicable instructions. Phase 12 ends with the single-document native shell. Keep E3 open. No Phase 13 work without explicit authorization.
- Check the Phase 01 dependency and reviewed Phase 02 history against origin before branching. Keep stacked changes focused. Do not merge automatically.
- Inspect Git status, diff, branch, upstream and relevant files. Preserve existing user changes, untracked files, settings and [license](LICENSE). Never reset, clean, overwrite unrelated work, rewrite published history or force-push. Stage explicit paths and review the staged diff. Confirm the intended repository before publishing. No secrets, personal paths or private data in commits.
- Work on one testable milestone. State the invariant, failing scenario and acceptance test before implementation. Avoid opportunistic dependencies, broad rewrites and unrelated formatting.

## Architecture and safety

- Preserve the inward dependency graph, typed byte and protocol coordinates, immutable snapshots, single publication owner and separation of publication from disk save. Document deviations in a new superseding ADR with evidence. Never silently promote provisional dependencies.
- Keep experiments outside production packages. Record reproducible inputs, output, limitations and environment. Model checks cannot satisfy native persistence, UI, security or performance gates. Before adoption follow [E1–E4](docs/architecture/TESTING_STRATEGY.md) as applicable.
- Update [requirement mappings](docs/architecture/REQUIREMENTS_TRACEABILITY.md) and [threat review](docs/security/THREAT_MODEL.md) whenever adding effects or changing authority. Use hosted approval only for explicitly optional workflows. Revalidate grants at execution.

- Keep a native Rust-first, local-first core. No mandatory sign-in, cloud, AI, paid service or browser runtime. Keyboard, pointer and accessibility actions share commands. Preserve plain files and offline language, test and debugging workflows.
- Before a consequential dependency or boundary decision, record the problem, alternatives, evidence, costs, security, accessibility, migration and reversal plan. Keep UI types out of document state. Tag asynchronous results with snapshot versions. Bound queues, I/O, worker lifetime and retained history. Never block input on analysis.
- Preserve bytes, line endings, composition and undo semantics. Use explicit coordinate units. Reject stale plans. Route multi-file changes through review, revision checks and recovery as described in [prior art](docs/research/PRIOR_ART.md). No blanket filesystem atomicity claims.
- Treat workspaces, extensions, tools and model output as untrusted. Do not execute project hooks on open. Require explicit authority for spawning, sensitive reads, writes, network and credential access. Fail closed for optional execution when enforcement is unavailable. No silent uploads, logging of source, secrets or prompts, or live writes from agents.
- Prefer safe Rust. Justify any unsafe boundary with documented invariants, a safe alternative analysis, review and targeted tests. Audit dependency origin, compatibility, license and update cost. Never weaken certificate or signature checks for convenience.

## Performance infrastructure

Keep the CLI independent and the benchmark tool downstream of core only through its optional buffer feature. Follow [benchmarking](docs/engineering/BENCHMARKING.md) and [regression review](docs/engineering/PERFORMANCE_REGRESSION_POLICY.md). Preserve raw samples and failures locally. Keep component data separate from process and UI results.

Read the [buffer contract](docs/engineering/TEXT_BUFFER.md) before changing text or coordinates. Keep Ropey private with LF-only metrics. No clamping, implicit normalization, unbounded snapshot retention or live writes by readers. Use the exact Version from the base snapshot. Validate the full batch before publishing and test CRLF seams, stale revisions, old roots and differential replay. Run Unicode conformance and bounded fuzz targets separately. Preserve failing seeds without committing user input.

Keep the [allocation and coverage probes](experiments/phase-05/README.md) in disposable packages outside the workspace. Use ordinary release binaries for timing. Check mixed batches with byte-identical replacements for both conflicts and redundant tree updates.

Read the [cursor contract](docs/engineering/CURSOR_ENGINE.md) before changing interaction state. Keep sets per view and validate both endpoints against the originating snapshot. Preserve anchor, primary identity and independent affinity. Use the buffer batch writer and prepare the resulting view before publication. Test adjacent replacements, new cluster seams, stale views and the independent flat model. Keep layout units out of logical scalar columns.

Read the [command contract](docs/engineering/COMMANDS.md) before changing dispatch. Bind pending work to its originating session stamp. Keep authority and input origin host-owned. Revalidate at execution through the same route for keys, sequences and macros. Preserve argument-free replay, bounded history handoff and denial tests. Do not expose a writer, grant or root to external callers.

Read the [history contract](docs/engineering/HISTORY.md) before changing publication or retention. Use one Timeline per live buffer. Test branching, CRLF seam inverses, monotonic versions, grants, all affected panes and the flat model. Keep maintenance and storage private to the host. Preserve damaged slots and require explicit protected storage. Checkpoint writes are separate from editing and file save.

Read the [runtime contract](docs/engineering/RUNTIME.md) before changing asynchronous work. Keep runtime control host-private. Use distinct owner lifetimes, checked snapshot results, explicit charges, bounded progress and one ordered writer. Do not wait on a worker from input dispatch or inside another job. Preserve cancellation before commit and report the real outcome afterward. Drain write receipts before releasing the host. Test shutdown, interruption, supersession, pressure and the integrated recovery scenario. Use isolated release targets for paired measurements.

Read the [renderer contract](docs/engineering/RENDERING.md) before changing presentation. Keep the CLI independent and graphics out of core. Check actual versions and viewport metrics for hit testing. Never infer an editable position from a partial line. Use the existing dispatcher and ordered storage receipts. Preserve dirty state through device recovery. Exercise the opt-in native probe only with a graphical session. Report geometry, real device, accessibility and presentation evidence separately.

Keep the macOS mixed CJK/RTL regression and seeded geometry suite on each native runner. Reject invalid shaping metrics before building hit maps. A failed presentation invalidates the frame. Exercise device notification, resize acknowledgement and exact save on a disposable fixture. Label Xvfb and headless Weston software results separately from physical GPU or monitor evidence.

For renderer performance changes use the [paired startup protocol](docs/engineering/RENDERING.md#startup-and-memory-review). Compare first present return across overlapping work. Keep the Windows loader separate from document authority, respect explicit backend choices and test fallback. Rebuild all UVs on atlas growth. Count retired resources separately from active capacities.

Read the [native UI contract](docs/engineering/NATIVE_UI.md) before changing controls. Project paint, hit tests and semantics from the same visible controls. Recheck commands on activation. Trap modal focus, default to Cancel and preserve edits through failed or stale receipts. Never read the clipboard for availability. Run clipboard probes only on an isolated display. Capture synthetic frames only. Test scale, command equivalence and modal isolation. Keep projection timing and GPU readback separate. Test English, Russian and Kazakh labels against the same action IDs. Mirror control bounds once and leave document coordinates logical. Cancel each read pass in tests. Never authorize document replacement from progress alone.

For native selection and accessibility, test reverse drag and Shift extension on scaled graphemes. Keep visible text on the active local adapter only, withhold stale or partial frames and never include it in diagnostics. Check NUL cut rejection on an isolated display. Compare complete synthetic captures with [compare-ui.ps1](benchmarks/compare-ui.ps1) on matching hosts. Inspect intentional changes separately. Never auto-promote a baseline.

## Verification and handoff

Read the [local storage contract](docs/engineering/WORKSPACE.md) before changing effects. Keep OS calls in axiom-workspace. Never grant filesystem access via a session, configuration file or recovered state. Bind authority to approved paths, check physical identities, preserve unknown stages and validate content again before replacing files. Do not weaken sync to improve latency. Acknowledge only the captured generation. Checkpoint intent explicitly when protection is required. Keep keys and decrypted records out of logs. Test stale grants, concurrent edits, external writers, damaged slots and all native lanes using disposable fixtures. Use a separate benchmark target to avoid replacing a running tool.

- Use the pinned toolchain and lockfile. Follow the [build and CI gates](docs/engineering/CI_STRATEGY.md), including the Rust floor, CLI smoke, dependency direction and supply-chain review. Validate normal use without network after provisioning. Never commit machine-specific tools, targets or test artifacts.

- For documentation, verify relative paths, source IDs, dates, status claims, table shape and consistency. Distinguish vendor evidence, historical reports, local observations and hypotheses. Record unresolved evidence. Keep English repository documents concise.
- Once a Rust workspace exists, run formatting checks, Clippy on supported targets, unit, integration and documentation tests with locked dependencies where applicable. Start with focused tests and run the affected suite. Include seeded differential, Unicode, property, cancellation, fault and recovery tests for relevant changes. Use disposable fixtures only. Preserve failing seeds.
- Exercise supported platform and assistive paths after interaction changes. Use [performance protocol](docs/engineering/PERFORMANCE_STRATEGY.md) for hot paths. Report hardware, versions, distributions and failed runs. Investigate reproducible regressions over 5%. Never infer a speedup from implementation language.
- Update PRD, decisions, risk register and roadmap when contracts change. Update progress with work completed, commands run, untested scope, assumptions and next authorized step. Report blockers honestly. Never mark a gate passed on a test that was skipped.
