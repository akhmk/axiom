# Technology decision brief

19 December 2026. [Evidence, versions and release dates](SOURCES.md). Observed versions are comparison anchors, not pins. Dates describe publication cadence, not maintainer capacity. Performance statements are hypotheses. Risk (L/M/H) estimates integration and upkeep combined for one engineer. Documentation judgments concern the linked reference surface. All choices need a locked dependency and transitive license review, supported compiler check, security advisory review and target build before adoption.

## Native foundation

|Candidate and evidence|Release, maturity, API and docs|Fit, boundary, portability and integration risk|
|---|---|---|
|Rust [T1 y18 a19]|1.100 announcement observed. Stable language, extensive book. MIT/Apache project with exceptions to audit.|Required. Ownership supports bounded snapshots without a tracing GC. H for FFI, build times and OS APIs. Unsafe code, deadlocks and unbounded allocation remain possible.|
|GPUI [T2 T24 x1 z1 a16]|0.3.0 docs, standalone Apache-2.0 project, separate font terms. Active December work, no guaranteed MSRV. Examples and reference, evolving API.|H. Integrated GPU UI on three desktops can reduce scaffolding. Verify text services and AccessKit path independently on current release, especially Windows. Reject if caret ranges or IME require a permanent fork.|
|wgpu [T3 r1]|31.0.1 Dec 2026, MIT/Apache, active major releases and detailed examples.|H. Explicit rendering control on D3D12, Metal and Vulkan paths. Test submission stalls, device loss, integrated GPU. Requires text shaping, atlas management and accessibility above it.|
|winit [T4 r2]|0.30.13 stable, 0.31 beta activity Dec 2026. Apache. Event API examples.|H with wgpu. Native window, input, scale and IME event ownership, no document accessibility or renderer by itself. Test event scheduling per OS.|
|Iced [T5 r3]|0.14.0 Dec 2025, MIT, guides/examples, pre-1 API.|M/H. Message-driven toolkit, evaluate custom editor widget if hand-built shell costs dominate. Confirm complex text, platform accessibility and repaint invalidation.|
|egui [T6 r4]|0.38.1 Dec 2026, MIT/Apache, frequent changes, extensive demos.|M for panels, H for full text surface. Immediate-mode approach warrants idle power and virtualized text tests. Check accessibility output and platform IME bridges.|
|AccessKit [T16 r13]|0.24.1 Jun 2026, multiple license files, architectural overview and adapters.|H. Test native text ranges, selections, actions and focus announcements with UI Automation, NSAccessibility and AT-SPI clients. Library presence proves no user outcome.|

Use a common replay trace, not a universal GUI abstraction. Compare GPUI against winit + wgpu with the same shaped text workload, focus traversal, candidate positioning, accessibility bridge and recovery from device loss. Keep platform input, commands and text snapshots separate. No double event loop. Identify a shaping/fallback library and software fallback strategy before the bake-off. Weight correctness and accessibility as vetoes, then p95 delay 35%, idle energy 20%, integration days 25% and projected maintenance 20%. Normalize each cost to the best passing measured value, smaller weighted ratio wins. Record uncertainty and retain ties if rankings change under ±10 percentage points.

## Data and services

For headless libraries accessibility is a host responsibility. Require cancellable progress events, stable ranges and structured error output. Desktop portability is provisional for every crate and downstream helper.

|Candidate|Maintenance and license evidence|Performance hypothesis, limitations and decision|
|---|---|---|
|Ropey [T7 r5 a17]|MIT, 1.6.1 Oct 2023, 2.0 beta Aug 2025. Good API and chunk docs. Stable-release gap.|M. UTF-8 char indexing, cheap clones worth testing. Map UTF-16 and grapheme boundaries explicitly. Measure retained snapshots.|
|Crop [T8 r6]|MIT, 0.4.3 Apr 2025, smaller pre-1 API with examples.|M/H. Byte-oriented alternative, test boundary handling, line metrics and snapshot edits. Audit optional features.|
|Piece tree / gap buffer / flat string [v2 u1 z1.1]|Design references only. Independent implementation avoids upstream code coupling but increases maintenance.|H for custom balanced tree. Compare fragmentation and line metadata vs rope, distant moves vs gap, use flat text as differential oracle. Never decode invalid bytes lossily.|
|Tree-sitter [T9 r7]|MIT runtime, 0.26.12 Aug 2026. Established bindings and query docs. Grammar terms and ABI separate.|M. Incremental reparsing, erroneous input and cancellation tests. Native parser code trusted only after review. No inferred symbol identity from syntax alone.|
|LSP [T18 R x29]|3.17 comparison baseline, not a latest claim. Detailed specification, CC-BY/MIT scopes. Server quality varies.|H. JSON-RPC client, negotiate encodings and optional features. Bound queues, supervise servers and reject stale edits. Measure initialization and payload copies.|
|DAP [T19 R2]|Version 1 capability model, overview and schemas. CC/MIT scopes. Adapter terms separate.|H. Reuse adapters instead of debugger internals. Test path mapping, cancellation and terminal requests. Launch is executable authority.|
|Tokio [T10 r8]|MIT 1.54.2 Dec 2026, mature guides and API.|M. Multiplex pipes and timers off UI. Compare bounded worker channels first. Separate CPU-heavy parsing from async workers, cap subprocesses.|
|ripgrep [T11 r9]|MIT or Unlicense, 15.2.0 Jul 2026. CLI guide and mature flags.|L/M. First compare bundled CLI JSON output against library integration. Stream, respect ignores, sanitize arguments, overlay unsaved buffers. Measure spawn cost on Windows.|
|gitoxide / gix [T12 r10]|MIT/Apache, 0.86.0 Jul 2026. Extensive crate docs, evolving interfaces.|H. Compare read-only status with pinned Git CLI including worktrees, ignored files and submodules. Disable implicit helpers. Keep write operations behind explicit authorization.|
|SQLite [R3 T22 d22 r21]|3.55.0 Dec 2026, public-domain core, detailed durability docs. Wrapper review separate.|M. Local derived graph cache, single writer and bounded readers. Benchmark checkpoints and contention. Keep DB off synced and network paths. A DB commit cannot publish source files.|
|Wasmtime [T13 r11 r14 a18]|51.0.2 Dec 2026, Apache family with additional terms to review, strong runtime docs, frequent upgrades.|H. Meter execution, cap memory and time, deny ungranted imports. Account for JIT startup and patch cadence. Native subprocesses require separate controls.|
|Component Model [T14]|Developing WIT interfaces and WASI previews. Mixed spec/repo terms. Toolchain and bindings require pinning.|H. Prototype only after command contracts stabilize. Compare host copy cost and version negotiation with a simple out-of-process protocol.|
|alacritty_terminal [T23 r12 r15]|0.26.0 Apr 2026, Apache-2.0 crate, API reference. Pre-1 coupling risk.|H. Reuse terminal state and parser. Own PTY/ConPTY lifecycle, scrollback quotas, selection, screen reader stream and guarded clipboard/URL actions. Test escape handling.|
|ACP [P2 P3 T20 r16]|Wire v1, separate schema versions, Apache repository, worked messages.|M/H. Typed process adapter, local stdio first. Compatibility fixtures and disconnect tests. Permission prompts cannot confine a process.|
|MCP [M2 T21 x27 r17]|2026-07-28 current retrieved edition, MIT repository, detailed but moving protocol.|H. Stateless request model. Keep version bridge outside core, bound tool output and validate every operation. Distinguish transport authentication from authorization.|

## Phase 02 shortlist and stop rules

1. After review, establish Rust stable MSVC and a reproducible test environment. Compare Ropey and Crop with the flat oracle on identical randomized traces. Consider a piece tree only for a measured shortfall. Reject any silent mismatch before timing.
2. Run the two native rendering probes above with an identical immutable document sample. If neither passes native accessibility and composition, evaluate Iced or platform-specific text controls. Do not select on FPS alone.
3. Exercise local replacement and journal failure contracts with synthetic scratch files. Test SQLite only as metadata or rebuildable cache. Produce decisions with rejected alternatives and rollback costs.
4. Specify Tree-sitter, language server and concurrency boundaries on paper. Defer integration, DAP, Git, terminal, extension VM, remote and agent runtimes to [roadmap](../../ROADMAP.md) dependencies. No runtime dependency is approved by this brief.
