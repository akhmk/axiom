# Validation strategy

**Release vetoes.** Lost or changed bytes, false success, unauthorized effects, inaccessible core workflows and silent stale mutations fail regardless of throughput. Store fixture revision, OS, locale, tool versions, minimal failing input, seed, operation log and expected result. Use synthetic workloads and isolated disposable paths.

## Phase 02 model results

Run from repository root with Node 24.14.0. No package install, files written, network calls or editor code.

```text
node experiments/phase-02/coordinates.mjs
node experiments/phase-02/recovery.mjs
```

Observed on Windows 11 Pro build 26300, 2026-12-19.

|Probe|Observation|Decision and limitations|
|---|---|---|
|[Coordinate oracle](../../experiments/phase-02/coordinates.mjs)|40 valid scalar-edge byte to line/UTF-16 prefix round trips across seven strings. Two CRLF interiors skipped and six astral scalars counted.|Keep distinct byte and UTF-16 units and explicit line-break boundary rules. Does not test rejection by Rust APIs or grapheme segmentation.|
|[Recovery classifier](../../experiments/phase-02/recovery.mjs)|162 cases from 3×3 edit/create/delete pairs, three observed states per target and two manifest validity states. 81 review, 45 conflict, 18 mixed, 9 abortable, 9 verify.|A crash after one write before progress logging would be misclassified by progress alone. Inspect observed identities and bytes. Pure model assumes distinguishable before/after tokens. No filesystem, rename or power-loss proof.|

## Required experiments before adoption

1. **E1, buffer and units, before M2 backend commitment.** Confirm Rust MSVC, linker, SDK and native dependencies. Record compiler, target, lockfile, feature combinations, machine and OS. Use nonsynced scratch. Compare a flat UTF-8 oracle with Ropey 1.6.1 and Crop 0.4.3, adapters configured for the same terminators. Generate 10,000 deterministic histories seeded 0 through 9999, each 100 operations on bounded samples. Cycle insertion, deletion, replacement, multiple selection, undo, redo, clone, lookup, inverse and branch. Sample boundaries from ASCII, CRLF, astral, combining, bidi and ZWJ fixtures. Retain 0, 8 and 64 snapshots. Compare bytes, cursor maps, equality after undo, versions and stable old snapshots at every step. Separately profile local typing, distant edits, long lines and 100 MiB data using [common protocol](../engineering/PERFORMANCE_STRATEGY.md). Archive generator, traces and peak memory. Zero mismatches before ranking.
2. **E2, storage, before M2 writable persistence.** Disposable local volumes only. Interrupt immediately before and after each stage, flush, replace and acknowledgement. Inject permission, space, busy and changed-identity outcomes. Restart twice. Check pre/post/conflict, protected draft, metadata and idempotence. Record certified operations per filesystem. Repeat two-file and rename schedules before M6, 1,000 generated schedules per OS. Separate process termination from controlled power-interruption evidence. Limit claims to tested mode.
3. **E3, platform, before M3 selection.** Sequentially render the same visible fixture, font, mixed scripts and cursor script in GPUI and winit/wgpu. Warm/cold startup, frame trace, memory, energy and 200% zoom. Reproduce on Windows with both GPUs, macOS and Linux Wayland/X11. Test screen readers, composition cancellation, device loss, two windows and monitor transitions. Reject missing accessible range or text operations before applying [weighted evaluation](../research/TECHNOLOGY_EVALUATION.md).
4. **E4, before external execution.** Verify declared execution profile using synthetic allow/deny resources, mock tool chain, canceled child and offline egress checks on every target. Independent security review before managed activation. If enforcement cannot be shown, leave capability unavailable.

No Rust environment, device lab or additional OS was provisioned here. Decisions requiring these experiments remain open. Do not reuse probes as production components.

## Test lanes once implementation exists

|Cadence|Checks and oracle|
|---|---|
|Every commit|Formatting, lint, locked unit, doctests and integration paths. Small seeded histories and golden command outcomes. Reject invalid spans, mixed revisions, privilege widening and unexpected I/O. Validate docs, ADR status and traceability.|
|Each PR|Minimal and supported feature builds, cross-platform headless tests, deterministic scheduler and cancellation interleavings, structured UI tree snapshots and local offline journey smoke. Review visual snapshot changes manually.|
|Nightly|Full property histories and pinned Unicode segmentation/bidi corpora. Fuzz owned text, command, manifest and protocol decoders for bounded failure. Stress stale replies, closed channels, file storms, slow tools, lost frames and quota exhaustion. Rebuild syntax and graph from scratch and compare.|
|Scheduled hardware runs|Real keyboard and pointer E2E, IME, DPI, screen readers and device loss. Matched performance distributions and energy. Track regressions with unchanged hardware and profiles.|
|Release|All supported OS, installer and rollback, crash and disk fault matrix, private/offline provisioning, supply-chain and policy checks, extended user tasks and independent accessibility review. Require all applicable [PRD gates](REQUIREMENTS_TRACEABILITY.md).|

Stateful properties include ordered nonoverlapping ranges, valid primary cursor, immutable prior generations, strictly increasing revisions even after undo, redo preserving chosen branch, one command publication per group, no partial observer view, no restored third-state overwrite and no stale authorization after cancellation. Check effects as well as return values. Minimize failures and retain counterexamples under consent and redaction rules.
