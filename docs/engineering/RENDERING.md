# Native desktop renderer • Phase 11

[ADR 021](../adr/021.md) · [code](../../crates/axiom-desktop/src/main.rs) · [design](../architecture/RENDERING.md) · [review gates](../architecture/TESTING_STRATEGY.md)

## Run locally

Provision dependencies with the pinned toolchain. Install system fonts and a supported native driver. Use a graphical desktop. For a disposable check, then ordinary use on a trusted local copy, run

```text
cargo build --release --locked --offline -p axiom-desktop
cargo run --release --locked --offline -p axiom-desktop -- --probe
cargo run --release --locked --offline -p axiom-desktop -- --font Consolas example.rs
```

On Linux, provision the display client's runtime libraries, including `libxkbcommon-x11.so.0` for X11 (Ubuntu package `libxkbcommon-x11-0`). The [first Xvfb run](https://github.com/akhmk/axiom/actions/runs/50656470287) exposed a dependency panic before window creation when that library was absent. The CLI stays independent of these packages.

The path authorizes opening that one file and user-requested replacement under the [Phase 09 basic metadata contract](WORKSPACE.md). Avoid files requiring preservation of ACLs, streams or unrelated attributes. No auto-save, automatic vault, crash recovery, or file browser. Keep a separate backup. Failed loads exit before editing. Unknown flags fail. The independent CLI remains usable without a display.

|Action|Binding|
|---|---|
|Move or extend|Arrow keys, Shift+arrows, Home, End|
|Place or add a caret|Left click, Alt+click. Escape clears secondary carets.|
|Edit|Committed text, Enter, Tab, Backspace, Delete|
|Scroll|Wheel or precise pixel deltas. Shift+wheel scrolls horizontally.|
|Select all, undo, redo, save|Ctrl+A, Z, Y or Shift+Z, S. Use Command on macOS.|
|Zoom, cursor, rebuild device|Ctrl/Command plus or minus, F6 cycles bar/block/underline, F5 retries.|
|Close|Dirty state refuses close. Save and close again or explicitly discard with Ctrl/Command+Shift+Q. Pending writes block close.|

Use `--steady` to disable blinking and `--ligatures` to retain the font's optional shaping features. Size, leading, weight, italic and tab width are internal configuration. No project-provided settings. The harness owns one native window and view. No final design system.

## Ownership and damage

- [Editor](../../crates/axiom-desktop/src/editor.rs) borrows a [Phase 10 host](RUNTIME.md). Open and decode on the read lane while discovering fonts. Install after grant and revision checks before starting the event loop. Keyboard and pointer actions obtain a fresh session stamp and run through Timeline. The single foreground owner borrows a matching immutable snapshot and selection set for presentation. Storage runs on the ordered writer with a 10 ms receipt timer only while busy. Subsequent edits stay dirty. Status and errors are local.
- [Window](../../crates/axiom-desktop/src/window.rs) requests one redraw for damage. Wait when idle, except focus-dependent 550 ms blink, active write and recovery deadlines. Skip zero size, suspension and occlusion. OS movement, maximize and scale notifications use physical surface size and logical font size. Reconfigure on dimension changes. Focus, caret and selection changes reuse the visible frame if its version and viewport still apply. Scroll, edit, resize and scale changes project the new visible interval. Scalar vertical navigation remains logical. Scroll origin uses an integer line and fractional row. The current view clamps horizontal travel to visible widths. No persistent byte anchor across remote edits.
- [Layout](../../crates/axiom-desktop/src/layout.rs) uses core line indices, borrows contiguous lines for lookups and joins fragmented lines. Transfer existing cache keys across projections. Retain one visible set of shaped rows, shared by identical source text for the active font and scale. Shape synchronously on a miss. No background layout result can be installed. For ordinary rows the measured layout costs below do not justify another queue. Revisit after profiling more diverse fonts, long contexts and wrapping. A stale frame cannot receive clicks. A stale set or stale decoration cannot be painted.
- [Scene](../../crates/axiom-desktop/src/scene.rs) maps oriented, normalized selections to visual cells, including a line-break marker, overlays primary and secondary carets, and accepts up to 256 versioned underlines with verified endpoints. Focus edge, selection, decoration, glyphs, caret and preedit use painter order within one scissored viewport. The GPU receives transient physical quads. Keep source, focus, ranges and actions available to future UIA, NSAccessibility and AT-SPI adapters. The tested UI Automation tree exposed the window only. High-contrast integration, text navigation by screen reader and OS reduced-motion settings remain open.
- Native key text and IME commits use the same insertion route. Preedit is transient, anchored at the primary caret with a candidate area. Focus loss, empty preedit and IME disable clear it. No marked-range replacement, clause styling, clipboard or full platform IME validation. Do not infer a key press is committed text.

## Text geometry and limits

Use cosmic-text advanced shaping per complete LF-delimited logical line. Core excludes CRLF terminators. System font discovery occurs once per host. An absent requested family falls back to monospace. Use installed fallback faces, their metrics and the font's missing glyph. Swash masks and color images share RGBA storage. Color font variants, missing outlines, invisible controls and missing script coverage need platform review. No font redistribution.

Map UTF-8 cluster intervals to extended graphemes. Union advances within one grapheme and interpolate legal stops inside a ligature. Reverse edge direction for odd embedding levels. The canonical caret at a bidi junction prefers the next logical cluster. Ties in pointer distance resolve in logical order. This cannot represent dual bidi affinity or font-specific ligature caret tables. Tabs use configured space advances. Choose the nearest visual edge including past line ends, then validate it through the originating snapshot before converting to a scalar position. Reject margins outside the window and blank space below the document. Empty lines map to their start. The bounded shaping interface tests glyph and word-or-glyph breaks with byte indices. Live editing uses unwrapped rows. Wrapped hit maps and bidi wrap convergence remain deferred.

Limit each projection to 512 rows, 4,096 bytes per paragraph, 65,536 text bytes total and 131,072 laid out glyphs. No overscan. A paragraph exceeding either text bound displays a non-interactive warning. This is degraded display, with no exact horizontal editing on that row. The core retains all bytes. No normalization. Zoom and display scale must yield at most 128 physical font pixels. Surface dimensions are limited to 8,192 per axis. System font metadata, native rasterizer scratch, driver allocations and total process memory are outside the explicit atlas budget. These limits are not a sandbox.

### Fallback and invalidation

The initial macOS arm64 [run](https://github.com/akhmk/axiom/actions/runs/50654305489) rejected three layouts. Seed 110011 reduced one failure to `資ع` at scale 0.5. Check advanced shaping advances, offsets, ascent and descent for non-finite values before layout. Exclude the offending face from this host's in-memory font database and reshape the original line up to twice. Never remove system files or rewrite source. Stop before removing the last face. Reject remaining invalid metrics and cluster ranges that do not index valid UTF-8. The exact failing system face was not identified. A missing glyph still depends on available fonts.

Occlusion, suspension and invalid size inhibit frame requests independently. F5 resets retry state only. Failed presentation discards the hit map and blocks pointer placement until a matching redraw. The document and pending storage receipts survive.

## Device contract

[Presenter](../../crates/axiom-desktop/src/gpu.rs) requests a surface-compatible low-power adapter. The Windows automatic path tries hardware Vulkan, then D3D12 on initialization failure or a CPU adapter. Explicit high-power and software requests use wgpu selection. Backend flags constrain the available choices. This is a preference. Enumeration can wake other GPUs. Use `--high`, `--software`, or constrain the backend with `--dx12`, `--vulkan` or `--metal`. Require wgpu default device limits, an sRGB surface, RGBA8 texture uploads and FIFO presentation. No special shader features. Actual driver compatibility requires testing. No second renderer. Limit queued presentation latency hint to two. The compositor chooses cadence. Refresh rates, VRR and input-to-photon latency need external evidence.

Use one [embedded WGSL shader](../../crates/axiom-desktop/src/quads.wgsl), one triangle-strip instance stream and one render pass. Convert sRGB to linear, blend straight alpha and encode via the surface. Mask coverage is separate from color. The RGBA atlas starts at 512² and the 36-byte instance buffer at 1,024 quads (1,085,440 bytes together). Grow to at most 2,048² and 65,536 instances (19,136,512 bytes per active pair). Excludes overlap with retired resources, surfaces, uploads, pipeline, staging, padding and native caches. No per-file shaders. Use physical cache keys for face, weight, raster size, glyph, offsets and flags. Maximum 16,384 entries and 512 pixels per tile side. Under pressure submit pending writes, invalidate tile coordinates and rebuild the entire batch after doubling the atlas side. At maximum size a previously populated atlas can reset once. If a fresh maximum atlas cannot fit the frame, reject it. Grow the instance buffer to the next power of two. Keep capacity until device teardown. Queue writes follow prior submissions. Atlas reuse never changes a submitted command's inputs out of order. Cold misses use uncached rasterization to avoid a second unbounded image cache.

On timeout or outdated surface reconfigure. On loss discard the device generation and rebuild independently of editor state. Handle callback errors on the next draw. Back off 100/200/400 ms then pause. Layout, budget and shader rejection pause immediately. Retry with F5. Save remains independent. A working window and responsive process are required. Native aborts, hung drivers, physical resets and power loss are outside this recovery evidence.

## Verification

```text
cargo test -p axiom-desktop --locked --offline
cargo test -p axiom-desktop --release --test native --locked --offline -- --ignored
```

[Geometry fixtures](../../crates/axiom-desktop/src/tests.rs) compare boundaries, extents, selection/caret counts, tabs and invalidation under 100, 125, 150, 175, 200 and 300 percent scales. The seeded property campaign covers 128 Unicode cases. Fonts differ by runner. Inspect changed geometry and representative native screenshots before accepting changes. No cross-platform bitmap approval. Test-only schedules inject adapter, surface, timeout, device, layout, shader and pressure outcomes. Simulated IME cancellation and a failed draw preserve undo.

The [window probe](../../crates/axiom-desktop/src/probe.rs) uses a disposable mixed document, scripted handlers, edits, undo/redo, selection and scrolling. Require both actual window and rendered viewport to reach 810 × 510 physical pixels. Signal device loss through the draw path, wait for scheduled recreation, verify unsaved state and two cursors, zoom and compare the saved bytes. Expect one `graphics failure Device` message and two successful initializations. A 60 s event-loop deadline covers stalled redraws, excluding blocked native calls. This exercises recovery from a notification. Physical loss, a hung driver and real OS input still require separate evidence.

## Allocation diagnostic

Use a disposable Rust 2024 package outside the workspace. Copy [allocations.rs](../../experiments/phase-11/allocations.rs) to src/main.rs and the desktop layout.rs and scene.rs beside it. Follow [Phase 05 allocator precautions](../../experiments/phase-05/README.md) with the ordinary release profile, a local axiom-core path, cosmic-text 0.15.0, unicode-segmentation 1.14.0 and stats_alloc 0.1.10. Start with the workspace lock, resolve offline and verify only the diagnostic allocator is added. Use a separate target and run locked offline. No timings from this probe.

On Windows, the first projection after font discovery allocated 212,093 bytes across 508 allocations and 63 reallocations. Reusing those three line shapes, a one-row scroll in 11,264-byte and 1,441,792-byte documents each allocated 1,703 bytes across 22 allocations and three reallocations. Each cached paint to a black-box sink recorded zero allocations. This isolates geometry and excludes GPU packing, drivers, OS events and worker threads. The second document reused warm fonts and rows.

## Local release observations • 2026-12-20

Windows 11 build 26300, Core i5-12450H, 16 GiB class, Intel UHD 30.0.101.1660, Vulkan, 120 Hz at 150%, 960 × 640 physical, system monospace 16 logical pixels, 1.4 leading, tabs 4. Rust 1.100.1 x64 MSVC with the locked release profile. 8,696,320-byte measured release executable. Uncontrolled host, cache, power, sync and background load. No forced cold cache. Local raw streams retained outside Git. No benchmark baseline promotion.

Use [render.ps1](../../benchmarks/render.ps1) on PowerShell 7 with `-Executable target/release/axiom-desktop.exe -OutputDirectory NEW_LOCAL_DIRECTORY`. Add `-Stress` for 100 MiB. Optionally constrain `-Backend vulkan` or `-Backend dx12`. Elsewhere use the same binary's `--bench FILE` for in-memory edits and scrolling, `--many` for 512 synthetic selections, `--busy` for synthetic runtime work. Do not pass personal files. Use a new directory per run. Require exit zero and the final passed record. Each frame row lists step, visible rows, shape misses, atlas hits, atlas misses and instances. The driver keeps at most 256 records. It shares [Phase 04 statistics](../../benchmarks/src/stats.rs). No p99 with 120 measured changes.

The matrix uses repeated mixed LF/CRLF Rust, Kazakh, combining text, emoji, Arabic, Hebrew and CJK. Each of 120 updates scrolls one row with reversals every 30. Insert and undo every 20 steps except in the selection exercise. Startup runs from main to first present return. Render spans CPU layout through present return, including acquisition waits. Input spans scripted dispatch and scroll work. End to end spans scripted input to next present return. FPS counts submission intervals, which can exceed refresh rate. Memory is maximum sampled process private commit at about 50 ms intervals. Time units are milliseconds except FPS.

|Fixture|First|Render median / p95|Layout p95|Input p95|End to end p95|FPS|Private MiB|
|---|---:|---:|---:|---:|---:|---:|---:|
|10 KiB|2192|1.16 / 16.32|0.113|0.154|16.87|117.03|301|
|100 KiB|2289|1.27 / 16.77|0.118|0.142|17.01|121.11|299|
|1 MiB|3022|0.84 / 16.41|0.108|0.148|16.74|120.58|298|
|10 MiB|1935|2.85 / 16.33|0.113|0.127|16.84|118.68|311|
|100 MiB|3771|1.67 / 16.46|0.108|0.135|16.96|116.21|416|
|1 MiB two-byte lines|2106|1.13 / 16.82|0.052|0.100|17.54|120.23|300|
|1 MiB single line warning|2319|1.13 / 16.74|0.011|0.032|16.94|125.13|300|
|Control|2525|1.55 / 16.60|0.075|0.078|16.91|123.14|297|
|Busy|2188|4.48 / 16.27|0.052|0.069|16.51|126.76|299|
|512 selections|2545|2.45 / 17.05|0.104|0.057|17.24|122.73|299|

- The 1 MiB run spent 41 ms discovering fonts, reached the window at 177 ms, spent 2,687 ms initializing graphics and 9.64/74.66 ms on first layout/batch. First view had 19 rows and three distinct layouts. Over the run 53,596 cache hits and 55 misses reflect repeated text. Steady batch p95 was 0.147 ms. Surface acquisition p95 was 15.74 ms. Of 120 software intervals, 57 exceeded 8.33 ms. The compositor's actual missed refresh count is unknown.
- Busy and control use the same source repeated 256 times. Background work clones and scans snapshots on a CPU worker while four native reconciliations and four protected session/history checkpoints run. Total process CPU was 4.06 s over 3.43 s versus 1.25 s over 4.46 s. Busy median render increased by 2.92 ms and median acquire increased by 3.34 ms. An earlier pair showed the opposite direction (0.52 versus 1.19 ms render). Consider pacing and device variation before attribution. The earlier single-line interval p95 of 110.91 ms fell to 16.94 ms on repeat. Moving per-frame output out of the measured loop and reusing visible layouts for cursor-only motion avoids work. Other uncontrolled changes preclude attributing the difference.
- Three alternating pairs with the same small control gave first-frame ranges 1.49–1.70 s on D3D12 and 0.89–1.90 s on Vulkan. Sampled private peaks were about 416–429 versus 287 MiB. Neither justifies promoting a fixed backend. Initial first frame during compilation reached 7.43 s. A separate seven-row Consolas window with steady caret consumed 31.25 ms process CPU in 6.136 s, about 0.51% of one core, with 351 MiB working set and 297 MiB private commit. This short sample does not establish long idle or energy behavior.
- Windows smoke passed on Intel UHD via Vulkan and D3D12, NVIDIA RTX 3050 Laptop 32.0.16.2124 via Vulkan and Microsoft Basic Render Driver via D3D12. Manual 150% inspection confirmed mixed-script output, color emoji, pointer placement, number insertion, keyboard undo/redo, save, select all and close. No physical loss, monitor transition, VRR, hardware IME, screen reader, Wayland/X11 or Metal/Retina runtime evidence. No GPU timestamps, hardware memory counters, idle GPU, whole-process allocation trace, thermal or battery evidence. Uncontrolled startup and memory exceed the 300 ms and 80 MB aspirations. Dispatch stayed below 8 ms p95 in the matrix. The entire presentation path exceeded it. No claim of 144 displayed FPS.
- Keep E3 and Phase 12 readiness open. Repeat at fixed power with cold/warm trial order, external camera, allocator profiling, driver capture, display changes and assistive text tasks. For Phase 39 match OS, fonts, DPI, frame cadence, file, actions, services, extensions and language features. Compare VS Code, Zed, Sublime Text and JetBrains in equivalent modes. Report Helix and Neovim with the terminal emulator and its costs separately. No competitive ranking from these data.

### Follow-up on 944262a

Same host and release profile, explicit Intel Vulkan, `render.ps1 -Stress -Backend vulkan`. One uncontrolled trial per fixture, 120 updates each. Times in ms. Private commit is the sampled peak in MiB. Rate counts submission intervals per second. Preserve the earlier run above for variance.

|Fixture|First|Render median / p95|Layout p95|Acquire p95|Input p95|Input to present return p95|Rate|Private|
|---|---:|---:|---:|---:|---:|---:|---:|---:|
|10 KiB|1316|7.548 / 8.534|0.072|8.173|0.070|8.736|147.35|286|
|100 KiB|1198|7.524 / 8.890|0.144|8.155|0.086|9.139|147.28|287|
|1 MiB|1182|7.809 / 8.743|0.093|8.126|0.087|9.012|137.56|288|
|10 MiB|1443|7.709 / 8.859|0.187|8.120|0.092|9.118|139.09|298|
|100 MiB|2381|7.920 / 9.889|0.218|9.515|0.103|10.093|124.35|403|
|Short lines|784|7.928 / 11.393|0.098|10.889|0.113|11.864|128.93|288|
|Long line warning|1255|7.848 / 9.306|0.014|8.904|0.052|9.547|133.67|287|
|Control|1223|7.615 / 9.295|0.171|8.587|0.121|9.555|139.25|286|
|Busy|1171|7.949 / 9.363|0.094|8.696|0.093|9.614|127.53|286|
|512 selections|1264|7.589 / 8.829|0.092|8.339|0.055|9.119|143.72|286|

On 1 MiB, graphics initialization took 962 ms. Median acquisition grew from 0.036 to 7.052 ms between runs while its p95 fell. The render median moved with acquisition. Do not infer an optimization or regression from this uncontrolled comparison. The 100 MiB first view still laid out just 19 rows. Busy recorded four scans and four checkpoints, 2.91 CPU seconds in 3.08 s against 0.83 in 3.00 s for control.

Windows probe passed on Intel Vulkan and again with `--font "Cascadia Code" --ligatures` on Intel D3D12, NVIDIA Vulkan and D3D12, and software D3D12. A shell invocation split one flag and failed argument validation before startup. Reran with an explicit argument array. These checks do not establish exact glyph coverage.

Idle observation used the 10 KiB fixture with `--steady --vulkan`, beginning two seconds after first present. Sample process CPU and Windows CIM GPU engine and process memory counters for this PID 15 times, sleeping one second between queries. In 22.05 s the process used 125 ms CPU (0.57% of one core, above the 0.5% goal), ending at 282 MiB private and 334 MiB working set. All 27 engine counters reported zero sampled utilization and the summed running counter stayed constant. Process GPU counters reported 258 MiB shared and zero dedicated. Counter scopes overlap, so do not sum them with the explicit 19,136,512-byte rendering budget or private commit. Sampling can miss activity. No energy or universal idle claim.

## Startup and memory review

Windows 11 on the same laptop, Rust 1.100.1 release, default low-power selection, Intel UHD Vulkan at 150%. The earlier fixed-resource numbers above are historical. No OS tuning, forced cold cache or power control. Local raw samples include failed experiments. No release baseline promotion.

- A diagnostic build using only wgpu's `MemoryHints::MemoryUsage` and extra timers sampled 124 MiB private on Vulkan and 128 MiB on D3D12 with the original fixed resources. Its automatic path spent 1,308 ms on instance/surface setup and 867 ms requesting an adapter. The locked wgpu-hal Vulkan allocator starts its free list at 8 instead of 128 MiB with this hint. D3D12 also changes heap sizes. Backend and driver behavior varies. The hint is advisory.
- Avoid enumerating both Windows backends up front. On Windows preload a Vulkan instance during document loading and font discovery for automatic low-power and explicit Vulkan launches. Use one existing blocking worker with no document access. An early same-scope attempt failed memory admission because open reserves the entire workspace share. A separate process-owned registration charges 96 MiB against the same global limit. This estimate does not cap driver allocations. The window checks the receipt every 10 ms during preload, ignores editing while pending and stops this timer on delivery. Only the foreground owner binds the surface and device. `loader_us` overlaps other startup work. `gpu_init_us` now covers the remaining foreground work. Compare total `first_present_return_us`.
- Reproduce via `benchmarks/render.ps1 -Executable NEW_EXE -BaselineExecutable OLD_EXE -OutputDirectory FRESH_DIR -Pairs 6`. Use trusted release binaries. The comparison uses the same mixed 1 MiB fixture and 120 updates per launch, reversing launch order each pair. Process peaks are sampled roughly every 15 ms. Six paired runs against 946afd8 gave the following medians. The two-pair script replay also passed. Small samples do not establish startup tail latency.

|Measure|946afd8|f1c02c8|
|---|---:|---:|
|First present return, ms|3,476|1,627|
|First present range, ms|2,702–3,685|1,276–1,686|
|Peak private commit, MiB|304.3|109.9|
|Peak working set, MiB|349.8|162.3|
|Median run p95 render, ms|8.901|9.082|
|Median run p95 layout, ms|0.131|0.159|
|Median run p95 batch, ms|0.198|0.223|
|Median run p95 input to present return, ms|9.208|9.405|

All six pairs favored the new build on startup and private peak. Vulkan loader time alone had a 1,378 ms median. Startup and memory aspirations remain open. No steady frame speedup observed. The small layout and batch increases warrant monitoring (28 and 25 µs). Surface acquisition p95 stayed near 8.3 ms. The allocation diagnostic above now records two allocations, 756 bytes and no reallocations per cached scroll on both file sizes. Cached overlay paint still allocates zero.

One separate default `-Stress` matrix passed all 13 workloads. At 100 MiB the first view projected 19 rows and returned at 1,617 ms with 265 MiB peak private commit and 0.132 ms p95 layout. Busy recorded four scans and four checkpoints. Dense text grew the instance buffer to 2,048 quads. A 2,048-ideograph series grew the atlas to 1,024². Its p95 layout reached 8.152 ms versus 0.173 ms for ordinary 1 MiB source. First-time shaping of distinct paragraphs remains a risk.

The disposable save and recovery probe passed on both physical GPUs with Vulkan and D3D12, and on software D3D12. A child process with only a nonexistent Vulkan driver manifest also passed using automatic D3D12 fallback. No global driver configuration changed.

Idle repeat on the 10 KiB document, automatic backend, steady caret, 20 samples. Over 39.20 seconds CPU was 375 ms (0.96% of one core). Between the first and last counter samples it was 109 ms in 31.14 seconds (0.35%). The initial sampling delay was 8.06 s. Keep the full result above the idle target. All 27 sampled engines had zero reported utilization and unchanged summed running time. End private commit was 132 MiB, working set 185 MiB and reported shared GPU allocation 106 MiB.
