# Native shell • Phase 12

[ADR 022](../adr/022.md) · [renderer](RENDERING.md) · [storage](WORKSPACE.md) · [runtime](RUNTIME.md) · [commands](COMMANDS.md)

## Use

Run `cargo run --release --locked --offline -p axiom-desktop` after provisioning. Supply one trusted local copy after `--` or start without a file. Use the platform title bar. The editor owns one document. No session restoration. Basic metadata policy applies to explicit saves.

|Action|Route|
|---|---|
|Create, open, add restricted folder|Ctrl+N, Ctrl+O, Ctrl+Shift+O or File. Folder membership does not start a scan.|
|Save, Save As, close, quit|Ctrl+S, Ctrl+Shift+S, Ctrl+W, Ctrl+Q. On macOS use Command for the primary modifier.|
|Navigate menus|F10 opens File. Left and right change menus. Arrows and Tab traverse enabled options. Enter or Space activates. Escape restores prior focus. Ctrl+Tab focuses the menu strip.|
|Context|Right click over text or Shift+F10. Alt+click adds a cursor. Double-click the same checked position within 400 ms to select a word. Drag within text or Shift+click to extend the selection. Wheel or drag a visible thumb. Shift+wheel scrolls across the visible lines.|
|Edit|Ctrl+A, C, X, V, Z and Shift+Z. Selection includes word, line and clear extra cursors. Standard editor Tab still inserts a tab.|
|View|Zoom with Ctrl plus or minus. Toggle relative numbers and blink in View. Use `--steady` for static carets, F5 for device retry and F6 to cycle caret shape.|
|Component review|Explicit developer option `--gallery` without a path. Type a component number. The mode dropdown switches between editable, read-only and disabled. Expand or collapse the tree, change density and navigate unfiltered rows with arrows, Page Up/Down and Home/End. F10 opens Help. Production menu, notification, progress and dialog states also run in the synthetic probe.|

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

Use `--high-contrast` for black surfaces, white text, brighter rules and cyan focus. This is an explicit launch option. No OS preference detection. Relative luminance ratios from sRGB tokens before blending are 15.44 for text on paper, 6.38 for quiet on panel, 7.41 for muted on raised, 5.46 for focus on pressed, 7.76 for error on raised and 6.81 for text on selection. Default selection fill against paper is only 2.27. High contrast raises this to 3.55 with 5.92 for selected text. Keep actual readability and assistive review open.

System UI families are Segoe UI, Helvetica Neue and DejaVu Sans with platform fallback. Logical sizes are 12 for small text and metrics, 13 body, 14 wordmark, 21 titles and 16 default editor monospace. Spacing steps are 2, 4, 6, 8, 12, 16, 24 and 32. Retain the Phase 11 Unicode shaper.

### Language and direction

Use `--lang en` (default), `--lang ru` or `--lang kk`. Unknown and missing codes fail before a file is opened. The [offline catalog](../../crates/axiom-desktop/src/locale.rs) requires all three strings per entry. English keeps existing command titles. Locale is process-local. System dialogs retain OS chrome. The wordmark, motto, key names, encodings and diagnostic output keep their original spelling. No automatic detection or claim of translation certification.

Use `--rtl` independently to mirror controls, menus, directional focus, gutter and rails. A single reflection maps layout to physical control bounds for paint, semantics and hits. Document offsets, source ordering, horizontal scroll direction and field text remain logical. This exercises shell geometry without implementing a full RTL writing system. Translated headers measure shaped labels and can omit the wordmark at narrow widths. Verify longer labels on each platform font before adding locales. Primary-modifier shortcuts can fall back to known physical letter positions on non-ASCII alphabetic layouts. Preserve ordinary text, composition, AltGr and Latin logical keys.

### Read feedback

Opening reports bytes read across the initial pass and the content recheck. A positive known total drives a progress strip and an accessible value from 0 to 100. The foreground requests a redraw on a whole-percent change. Unknown or empty totals remain indeterminate. Reads check cancellation between blocks up to 32 KiB. Decoding and an outstanding OS read may still take time. Only a successful, current, authorized receipt can switch documents, even at 100 percent.

## Ownership and effects

- [Window](../../crates/axiom-desktop/src/window.rs) owns transient state, OS events and invalidation. [Shell](../../crates/axiom-desktop/src/ui.rs) derives bounded draw operations, hit rectangles and accessibility nodes from the current viewport. No widget framework or writes in paint. The component cache retains at most 384 shaped labels and clears on scale changes. The developer tree projects six of 100,000 generated items. A failed presentation clears input targets.
- Header 38, status 26, gutter 54 and rails 10 logical units. Editor geometry is local to the inset. Subtract the origin for hit testing, add it for painting and IME. Clip glyphs with adjusted texture coordinates. Oversize rows stay uneditable. Thumb range horizontally uses visible line widths. The status uses one-based scalar positions. Cache exact dirty equality by current and saved versions and encoding for display. Invalidate on write receipt. Always check the actual document on close.
- [Actions](../../crates/axiom-desktop/src/actions.rs) resolve typed control intents. Keyboard, pointer and assistive routes share the same host. Editor actions use current registry availability and fresh session stamps. Dialogs hide underlying targets. Cancel has initial focus. Presentation controls, platform choices and clipboard transfer stay private to the host. The one-line developer field uses a separate 64-byte core session. Its composition preview is provisional.
- Open uses a cancellable runtime read and checks the originating version. A late cancelled result is discarded. Save As binds only after an ordered receipt. Only new destinations and the checked active path are supported. A changed generation prevents automatic close. Choosing a directory adds a restricted root without a file explorer. Native dialog and clipboard calls can block. General storage and permission failures need more specific recovery messages.
- Copy joins non-empty selections with LF. Reject embedded NUL before handing text to the OS. Cut requires successful copy before deletion. Paste dispatches text insertion. No clipboard polling. The application imposes a 1 MiB limit after OS transfer for reads. See [threat review](../security/THREAT_MODEL.md).
- The pointer uses `editor.selection.to` at validated grapheme boundaries. Keep the original anchor. Stop on release, focus loss, resize, keyboard or IME input, leaving the window, overlays or version mismatch. Skip targets outside the relevant control. No global capture or automatic edge scrolling. The field uses the drawn row and scrolled origin. Count bytes after replacement, hide the selected span during composition, and locate the candidate window at the field caret.
- Notices distinguish information, success, warnings, errors and save failures. Errors persist until dismissed. Coalesce repeats and retain up to four pending errors. Save failure takes precedence over ordinary errors. Drop overflow at the tail. Do not replay stale success notices. The task cancel affordance takes the notification area during a load.
- AccessKit projects roles, labels, bounds, focus, validation, disabled and selected states, shortcuts and live feedback. The [text bridge](../../crates/axiom-desktop/src/accessibility.rs) runs only for active clients after presentation. It exposes the visible logical rows, including horizontally clipped portions, and the primary selection when both ends are present. Count CRLF as one grapheme. Split word lengths above 255 for the wire format. Withhold text for disabled, over-budget, stale or unrepresentable frames, including any cluster over 255 bytes. Mixed-direction lines omit approximate horizontal metrics. No text mutation via accessibility payloads. UI Automation and the macOS adapter are enabled. Unix AT-SPI is disabled pending [dependency review](DEPENDENCY_POLICY.md).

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

For [allocation diagnostics](../../experiments/phase-12/allocations.rs) use a disposable Rust 2024 package outside the workspace. Copy that file as src/main.rs alongside the desktop editor, layout, scene, tokens, locale and ui modules. Use workspace versions of core and workspace via local paths, cosmic-text, unicode-segmentation and accesskit. Start with the workspace lock and resolve only stats_alloc 0.1.10 additionally, offline. Run separately from timing. The development sample recorded 1,281 allocations on first projection and 5,800 allocations plus 500 reallocations across 100 warm updates. Menu and scrolling tree totals were 9,889 and 37,317 allocations per 100 projections. Process-wide counts may include runtime activity. Cache churn and recurring string creation remain optimization candidates.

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

### Follow-up validation • 2026-12-21

Windows 11 on the same laptop, release build from `81b4f9d`. The previous [five hosted checks](https://github.com/akhmk/axiom/actions/runs/50793179823) apply to `13d2ad2` only. The following observations are local.

1. Launch with `--steady` in a test session. Use UI Automation restricted to the child window. Invoke Open, cancel, reopen a new temporary UTF-8 file containing ASCII and 日. Verify TextPattern.DocumentRange. Invoke Edit → Select entire document, reacquire the editor and verify TextPattern.GetSelection. Save As to a fresh sibling, compare all bytes, add the temporary folder, check the restricted access notice and quit. This passed with native Windows pickers. Earlier runs exposed ambiguous automation IDs and an event-only window. Match the process, dialog, control class and identifier together. Never automate by numeric ID alone.
2. Capture synthetic frames twice with matching OS, fonts, DPI, backend and palette. Redirect each successful `--capture-probe` stdout to its own TSV. Review the reference visually, then use [compare-ui.ps1](../../benchmarks/compare-ui.ps1) with `-Reference old.tsv -Candidate new.tsv` in PowerShell 7.2+. Default is exact. Investigate differences before allowing any per-channel or changed-pixel tolerance. The five standard frames matched a fresh build of `13d2ad2` exactly. A four-frame capture was rejected. High contrast intentionally failed standard comparison and its five frames were reviewed separately. No reference promotion.
3. The same isolated allocation fixture before and after label reuse recorded 5,800 → 0 allocations and 500 → 0 reallocations over 100 warm projections. Menu allocations fell from 9,889 to 1,303. Scrolling tree allocations were 37,799 → 35,034. Initial allocation requests rose from 201,883 to 202,555 bytes. Each type now has a borrowed-key lookup. The global 384-label limit remains. Reuse the status and gutter strings. These results exclude GPU work, OS callbacks and process residency.

Release projection latency in µs, 1,000 observations per case. Concurrent system activity was uncontrolled. Visible text simulates an active adapter projection without OS delivery.

|Case|Median|p95|p99|
|---|---:|---:|---:|
|Initialize|568.5|1107.9|1251.2|
|Update|3.8|7.2|8.5|
|Menu|8.5|12.9|14.2|
|Modal|5.6|8.2|8.9|
|Tree|110.3|175.7|512.8|
|Focus|3.0|6.2|6.9|
|Notice|2.9|5.0|5.1|
|Progress|38.15|68.9|202|
|Controls only|4.4|7.1|7.4|
|Controls and visible text|59.9|93.1|139.7|

An initial process series stopped after five good launches. The third candidate reached graphics loader completion but timed out before first present. Preserve the failure. No cause was established. In a new series with matched executable names in separate directories, six alternating pairs of `13d2ad2` and `81b4f9d` completed on 1 MiB with 120 interactions per launch. Median first present return was 637.20 → 637.13 ms, private peak 135.20 → 137.08 MiB, process CPU 890.63 → 929.69 ms, median shell preparation 46.45 → 32.50 µs and median per-run p95 input to present return 9.64 → 9.55 ms. These measurements predate the retry change. Do not infer an application launch or resident memory improvement. Median batch preparation increased 131.25 → 154.75 µs. Recheck GPU preparation and system variance.

After bootstrap, while the window is drawable and waiting for its first present, the scheduler allows three additional redraw requests at successive delays of 250, 500 and 1,000 ms. These are a recovery bound, not a latency target. They cannot unblock a hung driver. Occlusion, suspension, backoff or a successful frame disarm the startup timer. An explicit restart resets the retry count.

### Phase 12 scope review

|Brief sections|Evidence and remaining work|
|---|---|
|1–8, 16–17|Single-document scope, [prior research](../research/COMPETITIVE_ANALYSIS.md), original line icons, wordmark and native chrome. Keep discoverable menus and shortcut hints without persistent tool panels. No approved logo.|
|9–15, 18–24|Tokens, layout, native renderer, menu and button projections. Explicit contrast mode. Revisit small-screen localization and system theme following.|
|25–36|Input, selection, tree paging, checked state, overlays, scroll, alerts and progress. The tree is a limited one-level gallery. Rich task progress, deeper hierarchies and broader recovery actions remain open.|
|37–48|Real document, gutter, welcome screen, command routing, pointer and keyboard focus, async receipts and steady caret. No out-of-window drag capture.|
|49–58|Visible text, localized controls, mirrored layout and native effects verified within the scope below. Validate physical IME and screen readers per OS, clipboard ownership on isolated hosts and language quality. No enterprise backend or AI dependency.|
|59–68|Geometry, DPI, negative tests, allocation review, release timing, captures and native workflow. Physical Linux and macOS evidence, platform image references, power, 144 Hz, input-to-photon and budgets remain open.|
|69–77|Private desktop interfaces, existing command schema, [security review](../security/THREAT_MODEL.md) and [handoff](../../PROGRESS.md). No Phase 13 approval.|

### Localized shell and memory review • 2026-12-21

Windows 11, i5-12450H, Intel UHD Vulkan, 150%, 120 Hz, Rust 1.100.1 release. Compared `5c9ac7e` with `0aef61f`. The later disk regression is test-only. Run [render.ps1](../../benchmarks/render.ps1) with matched executable names, separate directories, `-BaselineExecutable` and `-Pairs 6`. Six alternating pairs on the 1 MiB mixed fixture, 120 interactions per process, no cache reset or power control. All 12 completed.

|Median across runs|Before|After|
|---|---:|---:|
|First present return, ms|1933.02|1851.27|
|Overlapping loader, ms|1761.43|1657.76|
|Sampled peak private, MiB|136.22|123.87|
|Sampled peak working set, MiB|189.49|177.30|
|Process CPU, ms|1539.06|1414.06|
|Median shell preparation, µs|32.40|36.25|
|p95 shell preparation, µs|358.30|362.40|
|Median batch preparation, µs|156.50|152.75|
|p95 input to present return, ms|9.34|9.42|

- The locked Vulkan allocator's memory profile starts at 8 MiB. A disposable 1–8 MiB manual block trial on this host reduced median private peak from 136.03 to 124.97 MiB across six pairs, but startup moved from 1783 to 1918 ms. Keep the advisory change specific to Windows Vulkan integrated Intel adapters. Each final pair also favored smaller private memory. Revert to MemoryUsage on allocation pressure, device regressions or a repeatable frame penalty. The manual profile can also change dedicated allocation thresholds.
- First present ranged from 1109 to 2144 ms on the candidate. In three separate diagnostic launches, sample only the fixture process's loaded graphics module names every 20 ms until first present. Both NVIDIA and Intel Vulkan driver libraries appeared in all three launches. Loader times were 1730, 1635 and 1135 ms. Sampling perturbs timing. This cannot attribute time to one driver or explain the previous post-loader timeout. Preserve normal driver discovery. No consistent startup improvement demonstrated.
- The same 10 KiB steady-caret procedure recorded 125 ms CPU in 30.262 s, 118.81 MiB private and 183.26 MiB working set at the end. The 80 MB idle, 300 ms startup and 8 ms p95 goals remain open.
- All 13 stress cases completed. The 100 MiB case recorded 96.6 µs p95 input processing and 2717.9 µs p95 shell preparation. The busy case completed four scans and four checkpoints. Recheck long-tail layout and large-file variance on a controlled host.
- Across 100 projections the allocation diagnostic counted 0 warm, 1303 menu and 34334 scrolling tree allocations. Transferring label ownership saved 800 allocations against the intermediate localized build. These are component counts only.
- To investigate shell variance, run the release `ui_projection_benchmark` test in two six-pair series, reversing the initial order. Verify distinct executables by hash and test inventory before timing. A shared Cargo output initially resolved both paths to one binary and was corrected before sampling. Each run has 1000 samples per mode. Median warm update moved 5.85 → 6.20 µs and 5.95 → 6.20 µs. Notice projection moved 6.45 → 6.90 µs and 6.50 → 6.90 µs. Menu deltas were +0.15 and +0.35 µs. The notice regression exceeds 5% in both series even without GPU work. Preserve localized labels and consistent hit geometry. Profile those projections separately before adding caches.
- Five normal and five contrast frames matched the earlier references within tolerance. Additionally captured five frames each with `--capture-probe --lang ru` and `--capture-probe --lang kk --rtl`. Reviewed translated text, menus, modal focus and mirrored placement. These localized frames have no approved baseline. The Windows picker and TextPattern procedure above passed in Russian and mirrored Kazakh before the final label ownership optimization. Leave actual screen readers, physical input methods and OS language review open.
