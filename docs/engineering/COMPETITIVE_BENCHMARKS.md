# Comparative benchmark protocol

No comparative measurements were made in Phase 04. A minimal AXIOM CLI is not a usable text editor and must not be ranked against one. Run comparisons only after AXIOM and the comparison build both meet the same readiness and correctness assertions, per workload. This operationalizes [Phase 01's protocol](PERFORMANCE_STRATEGY.md), not its historical version observations.

| Comparison family | Planned controls |
|---|---|
| Desktop editors | Visual Studio Code, Zed, Lapce, Sublime Text. Use the same displays, data and presentation boundaries. Keep VS Code enterprise policy/extension lanes separate. |
| Terminal editors | Vim, Neovim, Helix, and Emacs in terminal mode. Pin terminal version/configuration and include terminal resources and presentation; separately label pre-existing-terminal launches. |
| Desktop IDEs | JetBrains IDE by product and edition, Visual Studio Enterprise on Windows where applicable, and Emacs GUI as a separate graphical-editor lane. Compare like capabilities; record indexing/host differences instead of silently disabling correctness-critical features. |
| AI-enabled editors | Cursor, Windsurf and any equivalent AXIOM runtime only when ready. Measure editor-only with optional features off where possible. An agent comparison needs identical local replay inputs and separates human wait, inference, networking and tools. Mark inequivalent cells not comparable. |

## Workload constants

| Workload | Start → stop / correctness |
|---|---|
| Startup | Launch request → first correctly presented document, then separately → first correct sentinel edit and undo. Each app gets an equivalent prepared profile; onboarding and already-open reuse are separate. |
| Idle memory and CPU | After 60 s identical settling, sample 120 s. Attribute editor, terminal, helpers and language servers separately; report process-tree coverage. Same OS metrics only. |
| Open and edit | Open command → first navigable correct viewport, then full readiness. Script operations under equal settings and verify final bytes, Unicode boundaries and undo. Include long-line and mixed-ending lanes; no unmarked truncation. |
| Search | Query submission → first visible correct hit and separately → complete correct match set, same literal/regex mode, ignore rules and cancellation requirements. |
| Scroll | Same viewport, font, DPI, wrap, refresh rate, location and deterministic trace; compare presented frame-time distribution and missed refreshes. |
| Workspace indexing | Same pinned workspace and toolchain → predefined correct query set while reporting resource usage and background completion. Use a fresh-cache and a warm-cache lane. |
| Language intelligence | Same language, server/version/config and offline dependencies where possible; measure verified completion/definition/rename results. If a different built-in engine is integral, separate functionally comparable product-default results from a same-server lane. |

Use synthetic fixture IDs and hashes or a license-reviewed public corpus; never private projects. Identify each editor by exact version/channel/build and release configuration. Declare default and capability-matched configurations separately, including built-ins that cannot be disabled, extensions, optional cloud features, launch flags, language server settings and accepted correctness checks. Disable unrelated updates/network only consistently within explicitly isolated offline lanes; do not change operating-system safety settings.

Pin device and OS, storage, power plan, thermal bounds, display, keyboard/injector, runner version and warm-up. Use the same physical host; run seeded paired AB/BA blocks and preserve valid slow runs. Warm launches follow a deliberate warmup and complete exit. Cold requires documented reboot/conditioning; leave practical OS cache limits explicit. Do not use shared CI for authority. Record failures and unsupported cases rather than converting them to successful fast runs.

Publish only after authorization and privacy review: raw event outcomes, command/profile manifests, attribution scopes, units, uncertainty and exact workload versions. Use independent sessions as resampling units where observations correlate. A superiority statement needs equivalent correctness/features, a predeclared practically relevant effect (Phase 01 proposes at least 10%), and uncertainty excluding parity in the named lane. No general ranking follows from one workload.
