# AXIOM • dependency and review gates

**Phases 03 and 04 establish build and measurement infrastructure before the Phase 05 document core.** Read [progress](PROGRESS.md), [architecture](ARCHITECTURE.md), [requirements](docs/product/PRD.md), [risks](docs/engineering/RISK_REGISTER.md) and [performance protocol](docs/engineering/PERFORMANCE_STRATEGY.md). Milestones are evidence gates. One active stream for a solo maintainer. No production editor in M0 or M1.

|Milestone|Entry and dependencies|Independent deliverable and exit tests|Primary risk and fallback|
|---|---|---|---|
|M0 · Phase 01 strategy|Inspect workspace and evidence availability|Review the research, product hypotheses, gates and outstanding questions. Owner accepts or returns changes.|Moving evidence. Recheck critical claims before adoption.|
|M1 · Phase 02 architecture|Phase 01 dependency reviewed and authorization received|Design contracts, ADRs, threat model, traceability and scoped probes. Record open experiments. Owner review required before advancing.|Unproven choices remain provisional.|
|M1.5 · Phase 03 infrastructure|Reviewed Phase 01 and 02 in main and explicit authorization|Locked Rust workspace, CLI, local diagnostics, quality gates, tests, three-OS CI and dependency checks. No editor subsystems.|Hold if the build or verification baseline fails.|
|M1.6 - Phase 04 measurements|Reviewed Phase 03 in main and explicit authorization|Bounded native CLI timing, resource observers, seeded fixtures, schema, regression policy and smoke CI. No editor functionality.|Do not infer graphical or buffer performance from the CLI.|
|M2a · Phase 05 text storage|Merged Phase 04, owner authorization and E1|Versioned immutable snapshots, coordinates, mapped atomic batches and measured [buffer contract](docs/engineering/TEXT_BUFFER.md).|Stop on any differential mismatch.|
|M2b · Phases 06–09|Reviewed buffer and separate phase authorizations|06 cursors and selections, 07 commands, 08 undo/redo, 09 file lifecycle after E2. Complete PRD 00–02 incrementally.|Do not infer file guarantees from an in-memory commit.|
|M3 · native interaction|M2 invariants and E3 before toolkit commitment|One document, event loop, keyboard and mouse, IME, screen readers, accessible command routing and untrusted-open default. PRD 03–07 as applicable, bare latency and energy baseline.|Platform gaps. Revisit backend before feature investment.|
|M4 · professional loop|M3 stable input, local trust checks and task cancellation|In order, workspace/search, incremental syntax and LSP, tasks and PTY, DAP, Git and import. PRD 05–07 and 10–14,16. Run offline daily journey, server crash and extension-free latency tests.|Process failure or latency. Keep editing available with services disabled.|
|M5 · semantic plans|M4 versioned provider responses and command routes|Selection grammar and read-only cross-file plans. PRD 20 machine cases. Verify identical plans from UI and replay, no ambiguous writes.|False matches. Narrow Rust subset. No temporary direct multi-file writer.|
|M6 · transactional changes|M5 plan format, M2 save evidence and M4 validation tools|Dependency groups, approval, generation publication, explicit save, recovery and guarded undo. PRD 15,20,21 incl. user trials A/B. Execute all crash schedules.|Conflicting writers. Restrict publication or retain preview.|
|M7 · live architecture|M6 base and candidate snapshots, stable resolver IDs|Incremental graph and explained impact delta. PRD 22, compare full rebuild and labeled paths.|Unsound inference. Limit claims to supported edges.|
|M8 · optional agents|M6 review and containment design. Schedule after M7 for capacity.|Replay first, then ACP and controlled MCP tools. PRD 23 and independent review of OS enforcement. Verify build/run without AI.|Data disclosure. Disable unsupported execution routes.|
|M9 · extension infrastructure|M4 command contracts and M6 authority. M8 optional, no AI dependency.|Declarative packages first, then isolated commands, compatibility and recovery. PRD 17, denied capabilities and plugin author pilot.|ABI churn. Keep executable plugins experimental until proven.|
|M10 · enterprise deployment|M9 signed packages, local policy hooks since M3 and buyer validation|Offline policy, self-hosted management, optional remote workers last. PRD 30–32 for enabled scope, denial replay, certificate and outage drills.|Integration burden. Ship local controls independently.|
|M11 · production readiness|Accepted P0/P1, declared optional scope, licensing and security review|PRD 33, repeat supported OS matrix, upgrade and restore drills, publishable evidence pack, support owners and known limits. Independent release review.|Unsupported claims. Hold release or explicitly exclude optional surfaces.|

## Validation gates after architecture review

The Phase 02 brief permits designing experiments where execution is premature. The original M1 shortlist now has explicit gates in [testing strategy](docs/architecture/TESTING_STRATEGY.md). Run one experiment at a time before its dependent implementation. The two Phase 02 model checks leave all native probes outstanding.

1. **Environment and oracle.** Record approved Rust stable MSVC, SDK, linker, target triples and exact versions. Use disposable local nonsynced storage. Define byte, scalar, grapheme, UTF-16 and line invariants and reproducible seeds before choosing a buffer.
2. **Buffer.** Run one trace through a flat oracle, Ropey and Crop. Include random distant edits, long lines, snapshots and retained undo memory. Correctness veto first. Record timings and peak process memory on identical inputs.
3. **Storage E2.** Before implementing writable persistence, interrupt single-file replacement on disposable fixtures. Record guarantees by filesystem. Repeat with multi-file schedules before M6.
4. **Native text E3.** Before choosing a toolkit for M3, test GPUI then winit plus wgpu on the same sample and input, IME and accessibility scripts. Capture latency and idle work. Missing OS evidence leaves a provisional decision.
5. **Execution E4.** Before enabling external tools verify actual OS containment and approval behavior. Repeat for each new profile. Record accepted, declined or still-provisional choices at each gate.

Keep command intent independent of input devices, revisions independent of rendering, and proposal creation independent of publication. Add a boundary only when an experiment or consumer needs it. Security, performance and accessibility are continuous gates. Optional branches may be deferred with explicit scope recorded in progress.
