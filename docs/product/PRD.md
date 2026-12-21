# Product requirements • review draft 01

The [vision](PRODUCT_VISION.md) defines the contract. A priority indicates release importance, not automatic authorization to start work. M numbers reference [roadmap gates](../../ROADMAP.md). P0 blocks viability, P1 blocks professional replacement, P2 tests competitive advantage, P3 covers advanced and organizational deployments. Security and accessibility constraints apply immediately to each feature when introduced.

## User journeys

- **Individual maintainer** opens a folder without an account, searches while the server starts, edits with IME and multiple cursors, runs a local test, then recovers an unsaved draft after a restart.
- **Professional engineer** opens a multi-root Rust workspace, traces uses, stages a rename, excludes a dependency group, validates remaining changes, debugs a failure and stages selected Git changes without touching unrelated hunks.
- **Administrator** provisions a restricted workstation from a private bundle, disables network tools, verifies the developer can still refactor and debug, rotates the bundle and exports a redacted decision record.
- **Optional agent user** consents to a bounded context and cost, compares two staged plans with manual edits, rejects one and accepts the other only after rerunning checks against current buffers.

## P0 • foundation

The [headless runtime validation](../engineering/RUNTIME.md) covers work admission, late results and ordered recovery for 00–02 and part of 07. Native display and service interruption remain separate gates.

[Phase 12](../engineering/NATIVE_UI.md) adds a single-document shell, explicit native dialog and clipboard routes, byte-based read progress, localized and mirrored shell controls and a semantic control tree for 01–04, 07 and 16. Keep acceptance open until keyboard, pointer, IME, assistive and resource gates hold across supported platforms.

[Phase 11 evidence](../engineering/RENDERING.md) exercises the Windows input, presentation and explicit save path for 01–04 and 07. Keep M3 acceptance open for assistive access, IME, display transitions, clipboard and device recovery across platforms.

|ID / gate|Requirement|Acceptance|
|---|---|---|
|00 M2|Lossless text model, UTF-8 with and without BOM, LF, CRLF and mixed endings, safe unsupported input|10,000 seeded edit histories match reference text, ranges and inverses. Unedited save byte-identical. Invalid encodings remain read-only with export path.|
|01 M2|Grapheme navigation, multi-selection, undo branches and snapshots|Pinned Unicode segmentation corpus [x28](../research/SOURCES.md) passes applicable cases with documented tailoring. All overlap cases deterministic, old snapshots unchanged.|
|02 M2|Durable single-document saves and recovery|Interrupt every supported save transition. Reopen exact last acknowledged bytes or expose recoverable conflict. No overwrite of a detected external change. Disclose uncheckpointed draft interval, target ≤5 s under normal I/O.|
|03 M3|Native input and display on Windows, macOS and Linux|No browser runtime for core UI. Pass composition, cancel, paste, bidi, fallback, zoom, high DPI, focus and device-loss suite on each target. Linux Wayland and X11 separately before GA.|
|04 M3|Keyboard-first with full pointer and assistive access|Every editing command has discoverable keyboard and mouse routes. Complete open, select, edit, search and save with keyboard only, pointer command selection and NVDA, VoiceOver and Orca on corresponding systems. No focus traps at 200% scale.|
|05 M3–4|Responsive offline workspace|Open, edit, search, navigate, run local tasks and debug on preprovisioned offline machine. No sign-in, AI helpers or required external connection. Meet applicable [performance gates](../engineering/PERFORMANCE_STRATEGY.md).|
|06 M3 onward|Workspace trust and confidentiality|Untrusted open launches zero project code, helpers or downloads. Explicit allow for tools separately from file viewing. Denied actions fail closed across all entry points. Zero source payload in default diagnostics export.|
|07 M3 onward|Graceful degradation|Kill each background service during edits. No lost input in 100 cycles, status indicates failure, restart bounded, stale output discarded. No silent fallback to network.|

## P1 • professional workflows

|ID / gate|Requirement|Acceptance|
|---|---|---|
|10 M4|Files, multi-root, search and replace, ignored paths, large inputs|Results equal fixture oracle including unsaved overlays, cancellation acknowledged within 250 ms. 1 GiB reduced mode labeled. Multi-file writes remain preview-only until M6.|
|11 M4|Languages and project management|On locked multi-crate fixture, completion, signatures, hover types, definition, references, diagnostics and quick fixes pass 20 cases each. Test incremental vs clean syntax, shifted UTF-16 edits and server restart.|
|12 M4|Run, build, test, integrated terminal|On all platforms run and cancel ten jobs with reliable exit status and source-linked errors. Resize PTY, handle Unicode, block unsolicited clipboard writes. No surviving supervised children after cancellation.|
|13 M4|Debugging|Pinned adapter passes launch, verified break, step, watch, stack, continue and stop on each target. Missing symbols and bad mappings show actionable errors.|
|14 M4|Git and settings migration|Status and diff agree with reference Git on ten repositories. Stage only selected changes. Import supported keymaps, themes and exclusions with dry run, conflict report and exact revert. No script import.|
|15 M5–6|Deterministic local refactoring|With network denied, complete rename, inspect dependency groups, validate and undo a two-crate change. All seeded ambiguity, dirty-buffer and stale-base cases stop or preserve user work.|
|16 M4 onward|Usability across input routes|Repeat all shipped journey steps with keyboard, pointer plus text input, and supported screen readers. Announce progress, diagnostics and review status without relying on color. Zero missing actions.|
|17 M9|Extensibility baseline|A theme, language descriptor and custom command install offline, update and uninstall. Verify two compatible API revisions, reject incompatible packages before load, preserve core on extension crash.|

## P2 • differentiated workflows

|ID / gate|Requirement|Acceptance|
|---|---|---|
|20 M5|Semantic grammar and macros|Pass [trial A](DIFFERENTIATION.md), including repeatable selection, homonym and ambiguity tests. Human workflow timing after M6.|
|21 M6|Workspace transactions|Pass trial B. One in-memory publication, dependency-closed acceptance, stale approval rejection and recoverable history for supported saves.|
|22 M7|Live architecture|Pass trial C on declared build configuration. Show path, confidence, generation and missing evidence for every result.|
|23 M8|Optional provider-neutral agents|Pass trial D across ACP, local replay and MCP tools. Refusal, timeout and cancellation covered. All core journeys repeat with agent features removed.|

## P3 • advanced operation

|ID / gate|Requirement|Acceptance|
|---|---|---|
|30 M10|Organization policy and identity|Pass trial E and [control suite](../research/ENTERPRISE_ANALYSIS.md). Exercise signed policy, SSO, provisioning, restricted roles, revocation delay and offline fallback.|
|31 M10|Private supply chain, support and audit|Offline install and update from approved mirror with corporate CA. Reject tampered and replayed artifacts. Export decision evidence and resolve a support incident with no source disclosure.|
|32 M10 optional|Remote workspaces|Prove SSH host trust, policy parity and draft reconciliation under ten disconnect schedules. Validate WSL and container paths independently before advertising either.|
|33 M11|Production operations|Signed installers and update rollback on supported OS list, restore previous data format or documented safe migration, zero unresolved release-blocking correctness or security defects. Ship no preview capability enabled by default.|

Every release requires a published support matrix with tested OS versions, language coverage, device limits and known deviations. Scope an unavailable optional feature out explicitly. Never waive data protection, reliable offline core or accessible operation to hit a date.
