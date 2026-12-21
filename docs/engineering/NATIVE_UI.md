# Native shell • Phase 12

[ADR 022](../adr/022.md) · [renderer](RENDERING.md) · [storage](WORKSPACE.md) · [runtime](RUNTIME.md) · [commands](COMMANDS.md)

## Use

Run `cargo run --release --locked --offline -p axiom-desktop` after provisioning. Supply one trusted local copy after `--` or start without a file. Use the platform title bar. The editor owns one document. No session restoration. Basic metadata policy applies to explicit saves.

|Action|Route|
|---|---|
|Create, open, add restricted folder|Ctrl+N, Ctrl+O, Ctrl+Shift+O or File. Folder membership does not start a scan.|
|Save, Save As, close, quit|Ctrl+S, Ctrl+Shift+S, Ctrl+W, Ctrl+Q. On macOS use Command for the primary modifier.|
|Navigate menus|F10 opens File. Left and right change menus. Arrows and Tab traverse enabled options. Enter or Space activates. Escape restores prior focus. Ctrl+Tab focuses the menu strip.|
|Context|Right click over text or Shift+F10. Alt+click adds a cursor. Double-click the same checked position within 400 ms to select a word. Wheel or drag a visible thumb. Shift+wheel scrolls across the visible lines.|
|Edit|Ctrl+A, C, X, V, Z and Shift+Z. Selection includes word, line and clear extra cursors. Standard editor Tab still inserts a tab.|
|View|Zoom with Ctrl plus or minus. Toggle relative numbers and blink in View. Use `--steady` for static carets, F5 for device retry and F6 to cycle caret shape.|
|Component review|Explicit developer option `--gallery` without a path. Type a component number. The mode dropdown switches between editable, read-only and disabled. Expand or collapse the tree, change density and navigate the generated rows. F10 opens Help. Production menu, notification, progress and dialog states also run in the synthetic probe.|

## Design

The identity is **AXIOM** and **From First Principles.** No approved logo was present in the supplied files or repository. Reserve logo integration for the approved asset. The name is typeset as text. No substitute mark or third-party artwork.

The [tokens](../../crates/axiom-desktop/src/tokens.rs) use sRGB and physical snapping from logical units. The editor is the largest surface. One thin header and a quiet status strip keep actions and state visible without side panels. Native window controls retain platform snapping. Square edges, single rules, no animated transitions. Simple stroked file, folder and add icons accompany text. Dense menu labels include accelerator hints.

|Role|sRGB|
|---|---|
|Editor, panels, overlays|#111214, #18191D, #202228|
|Text, secondary, quiet|#E8E9EC, #ADB1BC, #969CA9|
|Rule, hover, pressed|#34373E, #30343C, #393E49|
|Accent and focus, active and inactive ranges|#9CB8FE, #344F79, #343C49|
|Success, warning, error|#83CFAC, #E1BD83, #FF9996|

System UI families are Segoe UI, Helvetica Neue and DejaVu Sans with platform fallback. Logical sizes are 12 for small text and metrics, 13 body, 14 wordmark, 21 titles and 16 default editor monospace. Spacing steps are 2, 4, 6, 8, 12, 16, 24 and 32. Retain the Phase 11 Unicode shaper. Labels are English. Action labels and shortcuts have a shared lookup. Format strings, long translations, mirrored layouts and full bidirectional interaction still need localization work.

## Ownership and effects

- [Window](../../crates/axiom-desktop/src/window.rs) owns transient state, OS events and invalidation. [Shell](../../crates/axiom-desktop/src/ui.rs) derives bounded draw operations, hit rectangles and accessibility nodes from the current viewport. No widget framework or writes in paint. The component cache retains at most 384 shaped labels and clears on scale changes. The developer tree projects six of 100,000 generated items. A failed presentation clears input targets.
- Header 38, status 26, gutter 54 and rails 10 logical units. Editor geometry is local to the inset. Subtract the origin for hit testing, add it for painting and IME. Clip glyphs with adjusted texture coordinates. Oversize rows stay uneditable. Thumb range horizontally uses visible line widths. The status uses one-based scalar positions. Cache exact dirty equality by current and saved versions and encoding for display. Invalidate on write receipt. Always check the actual document on close.
- [Actions](../../crates/axiom-desktop/src/actions.rs) resolve typed control intents. Keyboard, pointer and assistive routes share the same host. Editor actions use current registry availability and fresh session stamps. Dialogs hide underlying targets. Cancel has initial focus. Presentation controls, platform choices and clipboard transfer stay private to the host. The one-line developer field uses a separate 64-byte core session. Its composition preview is provisional.
- Open uses a cancellable runtime read and checks the originating version. A late cancelled result is discarded. Save As binds only after an ordered receipt. Only new destinations and the checked active path are supported. A changed generation prevents automatic close. Choosing a directory adds a restricted root without a file explorer. Native dialog and clipboard calls can block. General storage and permission failures need more specific recovery messages.
- Copy joins non-empty selections with LF. Cut requires successful copy before deletion. Paste dispatches text insertion. No clipboard polling. The application imposes a 1 MiB limit after OS transfer for reads. See [threat review](../security/THREAT_MODEL.md).
- AccessKit projects roles, labels, bounds, focus, disabled and selected states, shortcuts and live feedback. UI Automation and the macOS adapter are enabled. Unix AT-SPI is disabled pending [dependency review](DEPENDENCY_POLICY.md). No document text provider, complete assistive editing, high-contrast mode or screen-reader certification. Validation includes contrast, modal isolation, focus restoration and command equivalence. Windows automation exposed the editor, menus and status. This establishes only basic control discovery.

## Verification

Run the [workspace checks](CI_STRATEGY.md), `cargo test --locked -p axiom-desktop ui_tests` and the opt-in [native round trip](../../crates/axiom-desktop/tests/native.rs). Geometry regressions exercise 100, 125, 150, 200 and 300 percent scales without a platform-dependent font hash. Validate native appearance separately.

The synthetic `--probe` edits mixed text, checks undo/redo and selection, resizes, recovers from device notification, saves exact bytes, activates a context command through semantics, cancels a modal, discards the temporary draft, cancels a background open and reopens. `--clipboard-probe` also replaces the clipboard. Use **only on an isolated display**, as in the Xvfb job. No ordinary smoke run touches the clipboard.

Use `--capture-probe` only for visual review. It requires a compatible 8-bit sRGB surface with copy support. The synthetic run writes tab-separated `bgra`, step, width, height and top-down hexadecimal BGRA bytes to stdout for editor, menu, modal, welcome and progress frames. Decode into a 32-bit bitmap. Capture waits for GPU completion, so exclude its timing. It captures the actual surface before presentation, excluding window decorations and OS dialogs. Review clipping, contrast, alignment, focus and font fallback. Never capture personal data or commit raw outputs.

### Performance review • 2026-12-21

Windows 11, i5-12450H, 16 GiB, Intel UHD Vulkan, 150%, 120 Hz, Rust 1.100.1. Uncontrolled cache, power and desktop activity. Use the [paired protocol](RENDERING.md#startup-and-memory-review) with the preserved Phase 11 candidate and a normal release build. Six alternating pairs per series. Each launch processes 120 updates of the same 1 MiB synthetic file. These are process and submission measurements on a locked session, without a scanout measurement.

Repeated dirty comparisons after undo scanned equal content on each UI projection. In the first series median UI preparation was 645 µs. After caching by version the second series recorded 47 µs and a median per-launch p95 of 377 µs. Acquisition and scheduling differed materially between series. No isolated speedup claim.

|Median across second series|Phase 11 candidate|Phase 12|
|---|---:|---:|
|First present return, ms|1192|1473|
|Peak private / working set, MiB|111.9 / 165.9|114.4 / 169.3|
|Process CPU, ms|969|1297|
|Layout including UI, µs|71|117|
|Batch preparation, µs|118|149|
|Input handler p95, µs|85|86|
|Acquisition p95, ms|8.42|8.12|
|Input to present return p95, ms|9.29|9.46|

The wider startup spread includes 584–1893 ms in the baseline Vulkan loader and 682–1452 ms in the UI series, overlapping window work. The extra text and controls increase layout and batch work. CPU and startup regressions above 5% remain open for controlled profiling. Keep the 300 ms cold, 80 MB idle, 8 ms p95 and 144 Hz targets open. A separate steady-caret idle sample on a 10 KiB fixture took 21 process counter readings after an 8 s settling delay. CPU advanced 78.125 ms over 30.244 s, about 0.26% of one core. End private memory was 105.4 MiB and working set 170.6 MiB. This locked-session sample excludes power and foreground idle acceptance.

All 13 `benchmarks/render.ps1 -Stress` cases passed on the status-fix build, including 100 MiB, long lines, dense glyphs, 512 selections and three completed scans and checkpoints in the busy workload. The 100 MiB case reported 89.3 µs p95 input processing and 1092.6 µs p95 shell preparation. Do not compare the capture probe to these ordinary runs.

Run `cargo test --release --locked -p axiom-desktop ui_projection_benchmark -- --ignored --nocapture` for 1,000 observations per component using the Phase 04 statistics implementation. Preserve raw samples outside Git. The initial shell projection excludes process startup, discovery and presentation.

For [allocation diagnostics](../../experiments/phase-12/allocations.rs) use a disposable Rust 2024 package outside the workspace. Copy that file as src/main.rs alongside the desktop editor, layout, scene, tokens and ui modules. Use workspace versions of core and workspace via local paths, cosmic-text, unicode-segmentation and accesskit. Start with the workspace lock and resolve only stats_alloc 0.1.10 additionally, offline. Run separately from timing. The development sample recorded 1,281 allocations on first projection and 5,800 allocations plus 500 reallocations across 100 warm updates. Menu and scrolling tree totals were 9,889 and 37,317 allocations per 100 projections. Process-wide counts may include runtime activity. Cache churn and recurring string creation remain optimization candidates.

The local release component run gave the following microseconds, including projection and excluding GPU work. These synthetic samples are sensitive to scheduling and allocator state.

|Projection|p50|p95|p99|
|---|---:|---:|---:|
|Fresh shell|982.1|1730.5|2328.1|
|Warm update|8.2|48.4|145.3|
|Menu|28.0|91.6|213.7|
|Modal|20.5|26.3|42.5|
|Virtual rows|156.8|512.7|1084.7|
|Focus|20.6|38.5|85.9|
|Notice|19.9|34.5|81.4|
|Progress|41.2|79.8|274.5|
|Semantics|23.1|26.5|84.8|

### Remaining evidence

Repeat native file and directory selection, cancellation and Save As with an unlocked workstation. Validate clipboard ownership, IME composition, assistive reading, nested focus transitions and long translations per OS. The gallery is a limited review surface for input, toggles and tree rows. Rich validation, pointer drag selection, full localization and comprehensive pixel comparisons remain open. No approval for Phase 13 follows from a passing build.
