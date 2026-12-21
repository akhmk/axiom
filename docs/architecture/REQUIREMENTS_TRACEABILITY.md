# Product requirement coverage

PRD 03–04 and 07 also exercise translated control names, mirrored keyboard traversal, editor hit offsets and cancellation of either file read pass. Keep OS dialog localization separate from application labels. Test language and direction independently of document language and storage authority.

[Phase 12](../engineering/NATIVE_UI.md) covers parts of PRD 01–04, 07 and 16 under ADR 022. Desktop owns modal, clipboard, menu and accessibility actions. Workspace owns identity and durable save receipts. Check modal isolation, keyboard routing, synthetic native round trip, restricted folder access and saved-generation races. E3, assistive coverage and budgets remain open.

The [shell tests](../../crates/axiom-desktop/src/ui_tests.rs) map view-only selection extension to the existing logical position schema. Verify anchor direction, version guards, field limits and scaled geometry. Text disclosure is limited to the active OS adapter and current visible logical lines. Measure the text projection separately from inactive controls. Validate actual Windows TextPattern reading, native cancellation and fresh Save As separately from synthetic GPU comparisons.

Phase 04 [measurement infrastructure](../engineering/BENCHMARKING.md) exercises only CLI launch, held CLI resources and developer tooling. It does not satisfy editor product budgets, interactive readiness, text correctness or E1–E4.

[PRD](../product/PRD.md) IDs and milestones remain authoritative. ADR numbers refer to the [decision register](../adr/README.md). Acceptance summaries below supplement full original thresholds. Stages after M2 indicate planned delivery, not current implementation. E1–E4 are [validation gates](TESTING_STRATEGY.md). Each entry requires review before implementation.

|PRD|Stage|Owner and ADR|Dependency|Security constraint|Performance focus|Acceptance and verification|
|---|---|---|---|---|---|---|
|00|M2|Text 03,04|E1|Read-only unsupported encoding|Edit and snapshot costs|10k histories, exact untouched save, differential test|
|01|M2|Core 03,04,07,18|Unicode corpus|Validate versions, view and spans before mutation|Seek, boundary scan and cursor scaling|[Phase 06](../engineering/CURSOR_ENGINE.md) grapheme, overlap, remap and atomicity tests. [Phase 07](../engineering/COMMANDS.md) adds checked dispatch and history handoff. [Phase 08](../engineering/HISTORY.md) verifies branching undo and protected history restore.|
|02|M2|Storage 09,14,19|E2|Preserve drafts and third states|5 s draft target|[Local save and recovery](../engineering/WORKSPACE.md) tests cover draft revalidation and staged exits. Hardware durability and hard deadlines remain unverified.|
|03|M3|Platform 02,06,21|E3|Bound input and device lifetime|Frame, startup and idle targets|[Windows presentation and memory](../engineering/RENDERING.md#startup-and-memory-review) include GPU growth and fallback checks. CI exercises system-font geometry and Linux software surfaces. Physical device loss, non-Windows hardware, composition, bidi and DPI qualification remain open.|
|04|M3|Interaction 06,07|Assistive adapters|Consent accessible in trusted UI|Viewport and text queries|Phase 07 tests normalized inputs. Native keyboard, pointer and NVDA/VoiceOver/Orca tasks at 200% remain open|
|05|M3–4|Host 01,05,08|Local tools and E4|Deny remote dependency|Startup, input and energy|Offline full journey plus benchmark protocol|
|06|M3+|Broker 13,15|Trust states|Zero implicit execution or source export|Policy check latency|Restricted fixture, no helpers, downloads or markers|
|07|M2f, M3+|Supervisor 05,13,20|Bounded sessions|Invalidate failed grants|Backoff and responsiveness|[Runtime tests](../engineering/RUNTIME.md) cover cancellation, saturation, worker failure and late replies. Service kills and display validation remain open.|
|10|M4|Workspace 05,09,14|Root identity, overlay|Ignore exclusions and protect path scope|250 ms cancellation, large-file targets|Compare search oracle, label 1 GiB mode, preview until M6|
|11|M4|Language 04,08|Grammar and server|Approved launch only|Parse and LSP budgets|20 cases per language feature, restart and fresh parse comparison|
|12|M4|Task/PTY 05,13|E4 and native PTY|Explicit execution and clipboard rights|Bounded scrollback|Run/cancel ten jobs per OS, no supervised survivors|
|13|M4|DAP 08,13|Pinned adapter|Gate attach and evaluation|Session dispatch|Break/step/watch/stop and bad mapping fixture|
|14|M4|Git/config 13,14|Approved tools|No helper or imported script execution implicitly|Status outside UI|Ten repos, stage selected only, reverse settings import|
|15|M5–6|Language/plan 08,09|Resolver, E2|Review, validate read set|Preview cost|Offline two-crate rename and guarded undo with dirty buffers|
|16|M4+|UI 06,07|Command registry|Trusted accessible review|Announcement coalescing|All shipped routes independently usable without color|
|17|M9|Extensions 11,13|E4, package store|Verified API and grants|Activation overhead|Offline theme, language and command, two revisions and crash test|
|20|M5, trial M6|Semantic 07,08|Stable selections|No guessed binding|20% task target|Trial A, 100 cases, abstain on ambiguity and compare user times|
|21|M6|Transactions 09,14|E2 multi-file|No automatic third-state writes|Recovery time|Trial B, 1,000 schedules per OS, consistent generation|
|22|M7|Graph 10|Resolver and cache|Scope and provenance|500 ms body refresh|Trial C, 1,000 mutations, labeled precision and recall|
|23|M8|Agents 12,13|E4, M6|Isolated proposals only|10 ms broker, 2 s local stop|Trial D, two ACP implementations, local and MCP replay, disabled run|
|30|M10|Policy 15|Signed device state|Restriction intersection|Admin time|Trial E, 100 cross-OS decisions and 30-day simulated outage|
|31|M10|Distribution 11,13,15|Signing and mirror|Reject tamper and stale updates|Offline rollout time|Install, update, audit and source-free incident exercise|
|32|M10 optional|Remote 16|E4 on host|Host and policy pairing|200 ms definition target|Ten disconnect schedules and independent WSL/container gates|
|33|M11|Release 13,14,15|OS validation lab|Signed builds and reversible migrations|Full regression lane|Upgrade/rollback, no release blockers or default previews|

All 24 requirements have owners. GUI, full tool profiles, enterprise and remote are conditional on validation. Strict cross-host atomicity and universal arbitrary-CLI confinement are outside supported guarantees. Mandatory safety behavior still applies to optional features.
