# Native interaction and presentation

[Phase 11 implementation and measurements](../engineering/RENDERING.md) cover one unwrapped view. The remaining text describes the intended platform contract.

**First probe: GPUI 0.3.0.** Its [native desktop API](https://docs.rs/gpui/0.3.0/gpui/) and integrated GPU shell reduce the number of components to assemble. Apache-2.0, separate asset rights, evolving API and no guaranteed compiler floor. The fallback design combines [winit IME](https://docs.rs/winit/latest/winit/event/enum.Ime.html), [wgpu device handling](https://docs.rs/wgpu/latest/wgpu/struct.Device.html), [cosmic-text](https://github.com/pop-os/cosmic-text) for shaping/fallback and [AccessKit](https://github.com/AccessKit/accesskit) for assistive adapters. More control, higher integration cost. Iced is a candidate if window scaffolding dominates. egui chiefly suits auxiliary panels. See [maintenance and licenses](../research/TECHNOLOGY_EVALUATION.md). No toolkit is verified for AXIOM. Do not run both event loops together.

## Frame path

1. The OS event loop wakes on input, damage, timer or worker notification. Route by window and focus generation. IME owns composition before bindings. Dispatch logical commands. Update anchored scroll immediately using precise deltas, coalescing redraws without dropping input.
2. Compute pane geometry in logical pixels. Maintain an estimated prefix of row heights for unmeasured lines. Anchor top visible byte and fractional displacement as results refine. Layout visible rows plus one viewport of overscan each side as a starting limit. For a giant paragraph request cancellable analysis of required context. Never break bidi or shaping arbitrarily at chunk seams. Show partial progress, disable inaccurate hit testing.
3. Resolve script, language, paragraph direction, style and fallback faces. Shape runs with cluster-to-byte mappings, then wrap and reorder with line-specific bidi handling. Re-shape boundary runs when wrapping changes context. Cache by text and context digest, style, font version, scale, direction and wrap width. Keep cursor and selection overlays out of glyph caches.
4. Build clipped runs, decorations, selections and caret. Publish hit map and accessible text ranges with the same layout epoch. Expose document text beyond the viewport on demand, selection, diagnostic states, focus and command actions. Render a minimal monochrome surface with contrast, shapes, labels and system high-contrast support. Logo treatment deferred.
5. Reuse device-scoped glyph atlases keyed by face, glyph ID, variations, raster size and subpixel mode. Pin in-flight entries until completion. Evict cold pages under budget. Invalidate changed rows through wrap convergence, reuse scroll translations. Prefer full viewport submission until measured damage tracking wins. Schedule at most one outstanding redraw per window. Idle waits except meaningful cursor or animation deadlines.

## Platform and loss tests

|Target|Probe|Veto|
|---|---|---|
|Windows, Intel and NVIDIA|Mixed DPI monitor move, composition candidate placement, native text ranges via NVDA, D3D12 path in lower stack|Lost composition, hidden focus, driver-specific corruption|
|macOS|Metal, Retina to external display, native marked text and VoiceOver|Broken selection or accessibility navigation|
|Linux|Wayland and X11 separately, Vulkan, fractional scale, IME and Orca via AT-SPI|Missing text actions or unusable input|

Recreate per-window surfaces after resize or display change. Skip zero-size windows. Increment device epoch on loss, invalidate GPU handles and rebuild from CPU layout. Back off repeated failures. Try verified alternate adapter or software presenter only where supported. If neither works, preserve drafts and present native recovery/export options without claiming a working renderer. No editing state belongs to a GPU object. Share pure core and commands with a future TUI using a cell-grid presenter and terminal-specific key decoder.

Select a backend only after [E3 comparison](TESTING_STRATEGY.md), using Phase 01 correctness vetoes before weighted timing, power and maintenance costs. Windows evidence cannot substitute for macOS or Linux.
