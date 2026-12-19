# Subsystem budgets and measurement

These are **proposed allocations**, derived from [Phase 01 workloads and statistics](../engineering/PERFORMANCE_STRATEGY.md). No measured AXIOM speed. Gate whole traces separately. Component percentiles are diagnostic thresholds and cannot be added to predict end-to-end quantiles.

|Path|Planning envelope and rationale|
|---|---|
|Bare first visible content|Warm 150 ms median split into loader/config 30, window/device/font setup 70, 1 MiB read and text construction 25, first layout and present 25. Concentrate uncertainty in device setup. Cold 500 permits another 350 for OS and disk. Defer index, optional hosts and restored tabs.|
|First usable|Warm 250 median leaves 100 for focus, sentinel and undo. Warm p95 400, cold median 800. No project scan on this path.|
|Interaction|At 60 Hz retain about half the 16.67 ms frame for platform and compositor. Internal p95 8 ms planning split dispatch 0.5, edit and history 1.5, visible layout 3, scene/submit 2, queue margin 1. External p50/95/99 35/55/85 ms measured independently. CPU preparation p95 8 and presented interval p99 34.|
|Large file|100 MiB warm p95 750 ms implies ≥133 MiB/s if reading all bytes with no other cost. Try streaming construction. 1 GiB reduced viewport p95 3 s. Edits p95 16 ms, long lines 50. No truncation.|
|Syntax and tools|10 ms p95 incremental parse runs outside UI. LSP dispatch p95 5 ms, warm initialize median 1 s, first correct definition 5 s. Start server lazily, coalesce changes.|
|Search and indexing|100 ms p95 first warm hit, 500 all on 10k files. Stream first batch immediately. Rust fixture 30 s cold median readiness and 500 ms p95 single-body graph refresh. Demand queries preempt background scanning.|
|Extensions and agents|Extended warm startup median delta ≤100 ms and input p95 delta ≤5. Replay broker p95 ≤10 ms excluding consent. Added private memory ≤80 MiB excluding external model, reserve half for runtime and half for messages and staging. Disabled AI starts nothing.|
|Remote and energy|200 ms p95 definition at 50 ms RTT leaves 150 ms for server and dispatch with one round trip. Local echo unchanged. Bare idle ≤0.5% of one core means ≤5 ms CPU/s on average. No polling loop. Battery Wh ≤1.10× lowest comparable control.|

## Memory and admission estimates

Phase 01 Windows laptop has 12 logical CPUs and about 16 GiB RAM, only about 4 GiB previously free. Profile Intel and NVIDIA separately on local unsynced storage. Do not extrapolate to Linux or macOS.

- Bare private resident median 150 MiB planning shares: 60 platform, fonts and renderer, 30 document/history, 20 layout and accessible text, 16 queued payloads and scratch, 24 runtime and uncertainty. GPU allocations and mapped shared memory reported separately. A second pane shares document roots.
- Large-file peak private commit 550 MiB is a separate metric. Reserve 150 platform/runtime, 150 text plus metadata (1.5× 100 MiB hypothesis), 100 streaming/transient copy, 100 retained changes and snapshots, 50 margin. Avoid simultaneous full UTF-16 and UTF-8 mirrors. Instrument actual peak before admitting larger editable documents.
- Additional professional graph cache initial cap 128 MiB, about 3% of prior available memory. Start with four 32 MiB active shards including reverse postings. Account separately for server RSS, disk and helper quotas. Evict before indexing more. Do not promise caps on unmanaged external processes.
- Begin with 64 descriptor slots (16 per maximum CPU worker), payload bytes reserved globally, control path separate. Stream large inputs through leased chunks, cap any single queued data message at one quarter of the 16 MiB pool so a producer cannot consume it all at once. Apply per-producer aggregate limits too. Limit search result retention, snapshot leases, glyph pages and extension buffers. Coalesce, cancel, evict derived data, then degrade explicitly before refusing new work. Never sacrifice acknowledged content.

Record monotonic spans at input, dispatch, publish, worker queue, shaping, submit, present and effect acknowledgement. Track allocation bytes per keystroke, maximum queue age, live roots, glyph hit rates and dropped work. No synchronous tracing I/O. Reuse the Phase 01 repetition, warm/cold and paired regression protocol. Investigate repeatable >5% regressions. Incorrect text, blocked access or unauthorized effects fail regardless of timing.
