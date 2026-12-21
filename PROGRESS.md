# AXIOM • handoff, 2026-12-20


**Phase 08 document history implemented for stacked review. File lifecycle and native recovery guarantees remain gated.**

## Phase 08 handoff

- Follow-up checked [four hosted jobs](https://github.com/akhmk/axiom/actions/runs/50590695236) on f4051f0. Added timer-driven checkpoint and confirmed closed-pair expiry tests. Two exploratory reruns of the archived release binary (93e4a12 dirty) showed 1.22/1.47 s root jumps and 150/106 ms sync at 100,000 groups, one observation each. Background load uncontrolled. Keep the baseline open. No physical power test or sanitizer claim.

- The owner authorized Phase 08 while [PR #7](https://github.com/akhmk/axiom/pull/7) was open. Verified [hosted checks on b538eee](https://github.com/akhmk/axiom/actions/runs/50587180723) and its buffer and cursor ancestry. Main f49e131 lacks the prerequisites. Based `feature/phase-08-history-engine` on the command branch without merging.
- 20b97f3 added the document owner, reversible groups, branch travel, view restoration and protected two-slot format. 9168acf bounded grouped capture work and added command, differential, fault, native file and probe coverage. 93e4a12 added history benchmarks and CI smoke. See [ADR 018](docs/adr/018.md) and [contract, measurements and reproduction](docs/engineering/HISTORY.md). No new workspace dependencies.
- Local Windows x64 passed `cargo fmt --all -- --check`, locked offline workspace check (default, no default and all features), strict Clippy on all targets (default and all features), release builds, docs, dependency tree inspection, CLI help/version, three-launch validation and self-comparison. All four component smoke runs passed. Actionlint and cargo deny passed including advisories, bans, licenses and sources.
- 4199b11 fixed a reproduced failure where adjacent edits cancelled after inverse seam merging. The regression covers a fully cancelled batch and a mixed batch. The CLI benchmark correctly refused to replace an existing report. Repeated with a fresh result path.
- Rust 1.100.1 and 1.85.0 each passed 72 tests with `cargo test --workspace --locked --offline` and 73 with `--all-features`, including two documentation tests. Ran the separate release checks for Unicode, 128 MiB admission, 65,536 cursors and 10,000 generated histories each for buffer and cursor. New tests include two 256-case properties, replay against a flat model, invalid records, interrupted write and sync failures. Three bounded coverage runs completed without observed failures, the last with 10,429 inputs. No sanitizer run.
- Completed standard, 100 MiB and million-group release workloads with synthetic inputs. Keep full checkpointing and deep navigation off the input path. Persistence is disabled by default. Explicit sync has no automatic loss bound. Host privacy enforcement, physical power-loss behavior, native platform qualification and controlled performance baselines remain open.
- Verify hosted checks for the submitted head. Review #5, #6, #7 and this change in order. Recheck ancestry and retarget after parent integration. No automatic merge. Phase 09 requires separate authorization and E2 for native file guarantees.

## Historical Phase 07 handoff

- The owner authorized continuation while [PR #5](https://github.com/akhmk/axiom/pull/5) and [PR #6](https://github.com/akhmk/axiom/pull/6) were open. Both tips passed hosted validation, including [Phase 06 at d9beb24](https://github.com/akhmk/axiom/actions/runs/50514515520). Main f49e131 lacks those prerequisites. Stacked `feature/phase-07-command-engine` on d9beb24. No merge or history rewrite.
- f167766 added 53 typed commands, grants, stamped plans, history receipts, replay, modes and input resolution. ba9f4db added the benchmark and CI smoke. 1c0b9f2 checks grants before key precedence and adds cancellable one-shot completion. See [contract, measurements and reproduction](docs/engineering/COMMANDS.md). No dependency or CLI change.
- Local Windows x64 passed formatting, locked offline workspace checks across features, strict Clippy on all targets, rustdoc, release builds, feature graph, CLI help/version, three-process validation and comparison, plus buffer, cursor and command smoke. Cargo deny checked advisories, licenses, sources and bans. Actionlint passed.
- Rust 1.100.1 and 1.85.0 each passed 58 tests with `cargo test --workspace --locked --offline` and 59 with `--all-features`. Separate release checks passed the Unicode corpus, 128 MiB admission, 65,536-cursor limit and 10,000 generated histories each for buffer and cursor. The command suite includes two 512-case properties. The final isolated libFuzzer run completed 141,261 inputs in 61 seconds. No sanitizer, native input testing, controlled performance baseline or external execution.
- Verify hosted results for the exact head. Review #5, #6 and the command change in sequence. Recheck ancestry and retarget after parent integration. Keep history receipts bounded and host-private. Phase 08 needs separate authorization.

## Historical Phase 06 handoff

- The owner authorized Phase 06 while [PR #5](https://github.com/akhmk/axiom/pull/5) was open. Its pushed tip 4bf7515 passed [native and dependency CI](https://github.com/akhmk/axiom/actions/runs/50512453469). Main f49e131 lacks the buffer. Stacked `feature/phase-06-cursor-engine` on 4bf7515 without merging. Review the parent first and recheck ancestry before integration.
- Rechecked the Phase 05 short-line paste signal on isolated a46f14a and 4bf7515 trees with the same 4bf7515 runner, restricted to 100 MiB short lines and 100 paste samples per session, affinity mask 1, AB then BA. Median/p95 µs for A were 275.7/405.1 and 269.15/353.7, B 266.25/313.3 and 273.7/335.5. No consistent 5% increase. Conditions remain uncontrolled.
- c5386d2 implements per-view selections, logical navigation, literal occurrences, atomic plans and remapping. 6edaa5a adds [cursor measurements, optimization and test reproduction](docs/engineering/CURSOR_ENGINE.md), native smoke and stacked PR validation. No new workspace dependency. No visual layout, command registry or history implementation.
- Passed `cargo fmt --all -- --check`, locked offline workspace checks including no-default and all features, strict all-target Clippy, release builds, rustdoc and doc tests. Default and all-feature workspace suites passed 47 and 48 tests respectively on Rust 1.100.1 and 1.85.0. Checked the dependency tree, CLI help/version and three-process smoke with validation and self-comparison. Both buffer and cursor smoke passed. `cargo deny --locked check` and actionlint passed.
- Separate release runs passed 853 Unicode cases, 128 MiB admission, 10,000 buffer histories, 65,536 cursor admission/deletion and 10,000 cursor histories. The final coverage-guided run completed 34,937 inputs in 61 s. Standard and stress benchmarks, paired repeats and isolated allocation counts passed their correctness checks. The 10,000-cursor workload exceeds the large-file latency target. No sanitizer, controlled baseline, non-Windows performance or platform accessibility run.
- Check hosted results on the exact Phase 06 head. Next gate is review of both stacked changes. Phase 07 requires separate authorization. Keep the logical view independent of future visual x, layout generations and command authority.

## Historical Phase 05 audit of [PR #5](https://github.com/akhmk/axiom/pull/5)

- Confirmed draft head `feature/phase-05-text-buffer` at a46f14a, base f49e131 and the reviewed Phase 01/02 ancestry against origin. [GitHub validation](https://github.com/akhmk/axiom/actions/runs/50508815593) passed Windows x64, Linux x64 including Rust 1.85, macOS arm64 and dependency policy for **a46f14a**. The follow-up changes below have local evidence only.
- Reviewed the original Phase 05 brief. Mixed batches rebuilt identical ranges even though the delta excluded them. Filtered after overlap checks and reserved exact delta capacity. Added adjacent CRLF, unchanged-range and touched-line checks. Corrected memory workload positions and extended 1 MiB sampling. See [allocation, fuzz and performance results](docs/engineering/TEXT_BUFFER.md) and [isolated reproduction](experiments/phase-05/README.md).
- Rust 1.100.1 MSVC passed `cargo fmt --all -- --check`, locked offline workspace checks (default, no default features, all features), strict all-target Clippy and tests (default and all features), doc tests and release builds. Rust 1.85.0 passed both test configurations with warnings denied. Checked Cargo graph, CLI help/version, three-launch probe, validation, self-comparison and buffer smoke. `cargo deny --locked check` passed all four policies.
- E1 replay passed 10,000 histories. Separate release tests passed the pinned 853-case Unicode corpus, 128 MiB admission and 10,000 generated histories. Coverage-guided replay completed 139,389 inputs without a failure. No sanitizer run, controlled hardware baseline or native non-Windows timing. Keep the 128 MiB ceiling. Next step is review and hosted validation of the follow-up revision. No automatic merge or Phase 06 authorization.

## Initial Phase 05 handoff

- Branch `feature/phase-05-text-buffer` from merged [Phase 04](https://github.com/akhmk/axiom/pull/4) main f49e131. E1 comparison 01e4efa, production core and tests 9e30614, benchmark integration 99ec46b. See [contract, limits, reproduction and measurements](docs/engineering/TEXT_BUFFER.md).
- Passed cargo fmt --all -- --check, locked workspace check, all-target Clippy with warnings denied, workspace tests and release build. Also passed offline all-feature tests, all-feature Clippy, Rust 1.85.0 floor tests, cargo deny --locked check and actionlint. Release opt-ins passed Unicode 18, 128 MiB admission and bounded property fuzzing. Standard, stress and memory runs passed. Check hosted CI separately.
- The audit above updates the original open questions on allocation counts, timing repeats, coverage-guided fuzzing and non-Windows evidence.
- After review and explicit authorization, Phase 06 should first test anchor affinity at adjacent changes and CRLF seams against paired snapshots, then build grapheme-aware selections. Preserve original coordinates and the writer boundary. Earlier entries below describe historical milestones.

## Phase 04 audit and handoff

- Base: merged [Phase 03 PR #3](https://github.com/akhmk/axiom/pull/3), `main` at `ce85e05`, contains `28e3d5a`. [Phase 03 CI](https://github.com/akhmk/axiom/actions/runs/50502165413) passed all three native lanes and dependency policy; [merged main CI](https://github.com/akhmk/axiom/actions/runs/50502291429) passed. Local work uses `feature/phase-04-benchmarks` with the merged main as its direct base.
- Language audit (2026-12-19): before PR #3, default main `96f3290` had no Rust source, manifests or lockfile; exactly two legitimate dependency-free Node architecture probes, `coordinates.mjs` and `recovery.mjs` (1,090 + 1,829 bytes). They model Unicode offsets and crash-recovery outcomes, not an application. Development tip `28e3d5a` added 8,228 bytes across three Rust source files, workspace manifests and lockfile. After merge, main contains them too. Around 15:13 UTC the public GitHub languages API still returned only JavaScript, 2,919 bytes. This matches the former default-branch tree; [Linguist analyzes and caches the default branch asynchronously](https://github.com/github-linguist/linguist/blob/main/docs/how-linguist-works.md). There was no JS application, TypeScript/package.json, frontend framework or vendored implementation. No Linguist overrides: .gitattributes handles line endings. Probes retained.
- Developer tool `axiom-bench` and native `axiom-app` are separate, standard-library-only packages; neither depends on the other. See [commands and schema](docs/engineering/BENCHMARKING.md), [methodology and Phase 05 fixture contract](docs/engineering/PERFORMANCE_METHODOLOGY.md), [budgets](docs/engineering/PERFORMANCE_BUDGETS.md), [profiling](docs/engineering/PROFILING.md), [regression review](docs/engineering/PERFORMANCE_REGRESSION_POLICY.md) and [fair comparisons](docs/engineering/COMPETITIVE_BENCHMARKS.md). The owner's Phase 04 brief inserts a measurement milestone before M2; the document core is Phase 05. ADR 017 and the E1–E4 adoption gates are unchanged.
- Warm version-process startup and a separate gated held-process resource probe are the only native workloads. Immutable local result files; no user metadata or raw laptop observations published. No assertion about graphical startup, idle editor memory, sustained FPS, competitive performance or E1. Future editor subsystems remain unimplemented.


### Verified Phase 04 evidence

- Clean release code revision `2f6f63a`: one warm-up and twelve real CLI launches; all version banners and exit statuses correct. A separate held version process produced a Windows working set, high-water mark, private commit, virtual memory, thread count, total CPU and two interval-based idle CPU observations. Schema v1, Markdown report, a new baseline, rejection of baseline replacement and an inconclusive uncontrolled self-comparison were exercised. No percentile, regression verdict, graphical budget or competitor ranking from twelve launches. Raw measurements and laptop metadata stayed local.
- Native Windows pinned toolchain: `cargo fmt --all -- --check`, locked workspace check, strict all-target Clippy (default and all features), default and all-feature tests (18 and 19 test cases including doc tests), release builds default/with probe. Tested numeric units, nearest-rank tails, synthetic regressing higher/lower metrics, incompatible contexts, missing/invalid samples, version/EOF cancellation and timeout, invalid configurations and deterministic Unicode-safe generation. Two independent same-seed fixture files matched SHA-256; a small directory fixture was generated. A Windows extended disk-prefix bug found in initial smoke was fixed and verified by those real fixture operations.
- `cargo deny --locked check` passed advisories, bans, licenses and sources; actionlint 1.7.12 accepted both workflows. Reviewed staged changes, links, file sizes, secrets heuristics and zero-dependency graph. No package, framework, runtime or competitor software was installed for Phase 04.
- Three-OS benchmark smoke and separate weekly/manual/release observations are configured; local verification above is **Windows only**. Consult the PR checks for hosted results for the exact revision. No stress, cold, profiler or dedicated-lab run; no accepted cross-revision baseline. Phase 05 can use these generators and contracts after review and separate authorization; E1 still gates the choice of a buffer.

## Phase 03 handoff

- Phase 01 and 02 were reviewed and approved before integration. [PR #2](https://github.com/akhmk/axiom/pull/2) merged into main at `96f3290`. The approved Phase 02 tip `ff420cc` is an ancestor and the merged tree exactly matches it. Phase 03 uses `feature/phase-03-infrastructure`, branched from that main revision.
- [ADR 017](docs/adr/017.md) reconciles the infrastructure-only Phase 03 brief with the former M2 schedule. The virtual workspace builds one dependency-free `axiom-app` package. Edition 2024, resolver 3, Rust **1.100.1** with **1.85.0** minimum, committed Cargo.lock, no optional feature or new production dependency. The `axiom` binary emits help/version and local opt-in diagnostics; it does not edit files, run tools, access the network, or start a UI.
- Windows 11 Pro x64 build 26300, MSVC 19.51.36260 and Windows SDK 10.0.26100.0. Verified formatting, workspace check, Clippy with warnings denied, 3 unit + 5 integration + 1 doc test, both feature modes, release and profiling builds. Rust 1.85.0 also passed the test suite with warnings denied. Verified the release executable's help/version and statuses 0, 1, 2, plus the one-node Cargo metadata/tree. Tests and builds ran locked and offline after provisioning.
- Verified cargo-deny 0.22.3 with all four checks (advisories, bans, licenses, sources), and actionlint 1.7.12 for the GitHub workflow. Windows, Linux and macOS hosted validation is configured; do not infer a hosted pass from local results. Native Linux/macOS results need the corresponding runners.
- See [development setup](docs/engineering/DEVELOPMENT_SETUP.md), [build system](docs/engineering/BUILD_SYSTEM.md), [dependency policy](docs/engineering/DEPENDENCY_POLICY.md), [CI strategy](docs/engineering/CI_STRATEGY.md), and [code quality](docs/engineering/CODE_QUALITY.md). MIT unchanged. No benchmark measurements, production certification, or security contact is implied.
- Next gate: review the Phase 03 PR and verify hosted results before adopting its foundation. Do not begin Phase 04 without authorization. E1–E4 and production prerequisites remain unchanged; no buffer, filesystem, GUI, LSP, agent or enterprise code was implemented.

## Historical Phase 02 stop point (superseded by the handoff above)

**Phase 02 design ready for architecture review. Phase 03 is not authorized.** No production packages, toolchain installs, editor benchmarks, accounts or licensing changes. AXIOM remains a working name. Current license MIT.

## Phase 02 handoff

- The owner authorized design work. Fetched Git history and confirmed origin/main 53cb2cd is an ancestor of the unmerged Phase 01 tip 25b592f. Created feature/phase-02-architecture directly on that dependency. Review against docs/phase-01. Recheck ancestry before eventual integration if the parent is squash-merged.
- Reviewed all required Phase 01 document groups and PRD 00–33 (24 entries). Research, matrix, enterprise, trials, risk, technology and methodology gates are present at desk-research level. No competitor claim substitutes for a benchmark or a runtime guarantee. Clarified ADR statuses, corrected the previous all-probes-before-core sequencing and checked current protocol and platform documentation in the relevant contracts.
- [Architecture](ARCHITECTURE.md) indexes 22 architecture documents, two security documents and 16 [ADRs](docs/adr/README.md). [Traceability](docs/architecture/REQUIREMENTS_TRACEABILITY.md) maps product acceptance through M11. No enterprise backend or application implemented.
- Two Node 24.14.0 probes passed. Run node experiments/phase-02/coordinates.mjs and node experiments/phase-02/recovery.mjs. Observed 40 checked valid offsets and 162 classified model states. See [limits and outstanding E1–E4](docs/architecture/TESTING_STRATEGY.md). No native performance, filesystem durability, graphics, accessibility or containment proof. cargo, rustc and cl remain unavailable on PATH.
- Review decisions on single ownership, Unicode units, local authority, journal scope and initial single-library packaging. Revisit GUI and buffer choices only on measured evidence. Outstanding signing, sandbox profile and device-lab questions block respective adoption, not document review.
- Consistency checks inspect relative Markdown links, table widths, ADR fields and exact PRD ID coverage. The architecture review identified one outdated toolkit gate label and aligned the keybinding default order with managed policy. Check whitespace with git diff --check and rerun both model scripts before handoff.

## Historical Phase 01 record

## Inspection and history

The initial workspace contained zero entries including hidden files, no Git metadata, no parent repository, code, configuration or instructions. During research the owner identified [akhmk/axiom](https://github.com/akhmk/axiom) as the commit destination. Fetched origin/main at 53cb2cd (Initial commit, LICENSE only), based docs/phase-01 on that commit and retained LICENSE unchanged. No unrelated files should be staged.

|Observed locally|Implication|
|---|---|
|Windows 11 Pro x64 build 26300, PowerShell 7.7.0|First test host only. macOS and Linux results unavailable.|
|Intel Core i5-12450H, 8 cores / 12 logical processors, about 15.7 GiB visible RAM, about 4 GiB free when inspected|Remeasure memory pressure and thermals before trials.|
|Intel UHD and RTX 3050 Laptop graphics, about 136.6 GiB free on C drive|Pin GPU, display, storage class and power configuration before baselines. Workspace in OneDrive path, sync behavior unverified. Use separate disposable local storage for save tests.|
|Git 2.47.1.windows.2, Node 24.14.0, ripgrep 15.2.0, VS Code and WSL launchers found|Installed editor version, WSL distro and Python runtime unverified. Python command resolved to WindowsApps.|
|rustc, cargo and rustup unavailable on PATH and default Rust locations absent. No cl, clang, cmake or nvim on PATH.|No Rust build attempted. SDK, linker and alternate installations need confirmation. No dependency installation authorized by this phase.|

## Review packet and gate assessment

|Gate|Output and status|
|---|---|
|Products, architecture and lifecycle|[Analysis](docs/research/COMPETITIVE_ANALYSIS.md), [matrix](docs/research/COMPETITIVE_MATRIX.md) and [register](docs/research/SOURCES.md) cover named comparators, Qt Creator and Codex CLI. Desk research complete with explicit unknowns.|
|Enterprise and users|[Enterprise controls](docs/research/ENTERPRISE_ANALYSIS.md) and [pain evidence](docs/research/DEVELOPER_PAIN_POINTS.md) separate documented capabilities, reports and proposals. No procurement assurance or representative frequency claim.|
|Originality and feasibility|[Prior art](docs/research/PRIOR_ART.md), [hypothesis trials](docs/product/DIFFERENTIATION.md) and [candidate review](docs/research/TECHNOLOGY_EVALUATION.md) define falsifiable gates. No selection or novelty claim.|
|Product viability|[Vision](docs/product/PRODUCT_VISION.md), [PRD](docs/product/PRD.md) and [commercial strategy](docs/product/COMMERCIAL_STRATEGY.md) define priorities, buyer tests and licensing consequences. Demand unvalidated.|
|Engineering|[Performance protocol](docs/engineering/PERFORMANCE_STRATEGY.md) and [risk register](docs/engineering/RISK_REGISTER.md) set budgets and stop rules. In-memory example check with mocked file writes counted 100 matching files and 50,001 functions. Durations 1…1000 produced 500.5, 950 and 990 for median, p95 and p99. No OS automation or competitor measurements.|
|Continuity|[Roadmap](ROADMAP.md) and [agent rules](AGENTS.md) constrain scope and testing. Review remains the entry gate.|

Documentation verification covers relative links, table widths, bracketed evidence IDs, expected file set, Git whitespace and retained license. It does not prove every linked page is still accessible, every feature works in every build or every upstream release is current.

## Decisions still open

- Assumptions proposed for review are a single active engineer, Rust multi-crate users first, three native desktop targets, supported local filesystems before remote or synchronized storage, and no required hosted services. Confirm available reviewer and test hardware.
- Recheck volatile commercial terms, exact package hashes and compiler compatibility. Resolve Lapce feed discrepancy and sample actual installed feature paths, especially IME, accessibility, extension execution and remote management. Missing dates are labeled in the register.
- Establish shaping, bidi, font fallback, software rendering, recovery key storage, maximum supported files, filesystem guarantees, snapshot retention, graph configuration and policy expiration behavior through experiments. No architecture approval yet.
- Obtain permission before user outreach. Validate demand, migration friction, pricing, support capacity, source redistribution and naming with appropriate users and counsel. No trademark clearance.
- Benchmark budgets and trial sizes are hypotheses. Validate platform drivers, instrument overhead, fixture manifests, statistical uncertainty and workload equivalence before reporting results.

## Historical Phase 02 next step

Stop for owner review of architecture and [roadmap](ROADMAP.md). Only after review and explicit Phase 03 authorization, verify the reviewed Git baseline, SDK, linker, approved stable Rust toolchain and proposed core MSRV in nonsynced scratch. Run E1 against the seeded flat oracle before choosing a concrete rope. Gate single-file writes on E2. Do not begin GUI or optional subsystems alongside the headless core.
