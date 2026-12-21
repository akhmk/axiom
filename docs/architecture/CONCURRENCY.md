# Scheduling and concurrency

[Phase 10 implementation](../engineering/RUNTIME.md) implements the local CPU, blocking read and single ordered storage domains in axiom-workspace. Stream services and graphical dispatch below remain design targets.

One foreground writer owns current workspace roots and per-window interaction. An immutable snapshot can cross threads by shared ownership. A sync worker pool handles CPU costs. Use one blocking storage lane for journals per active volume within a global cap. Introduce a shared Tokio runtime only when simultaneous subprocess pipes, timers and remote I/O warrant it. Never nest executors or await a response from the event loop.

|Lane|Work and ordering|Saturation response|
|---|---|---|
|Foreground|OS input, focus, IME, permission decisions, bounded edits, publication, frame submission|Process input before background completions. Merge motion/scroll and redraw only. Never drop committed text or reorder commands. Pause admission visibly if exhausted.|
|Interactive CPU|Visible shaping, parsing, completion filtering, large candidate construction|Latest request per pane/document wins, reserve capacity against index saturation.|
|Background CPU|Search chunks, graph rebuilds, Git diff, file list and reconciliation|Round-robin by workspace, yield after each chunk, age waiting jobs without taking the interactive reservation.|
|I/O sessions|Watcher, LSP, DAP, PTY, Git child, extension and agent streams|Bound by bytes and messages. Preserve protocol order, separate control/cancellation from data. Stop reading with flow control or terminate nonconforming producer. Drain stderr independently.|
|Storage|Save preparation, replacement, recovery, checkpoints|One ordered writer per affected path set. Coalesce obsolete draft checkpoints only. Explicit save returns Busy before admission or a tracked outcome after admission.|

Start CPU pool at max(1, min(4, available logical CPUs minus 2)), preserving headroom for input, drivers and servers. At most pool size minus one bulk jobs when size exceeds one. Single-worker targets interleave bounded chunks. No per-file task flood. Charge leases to [budgets](PERFORMANCE_BUDGETS.md) before enqueue. Start with one running and one superseding pending job per key, global bounded work slots and payload caps. UI try-send never waits. On invalidation overflow set resync-required. For durable work never acknowledge until admitted. Constrain child output and execution separately from host memory.

## Race and shutdown rules

- Deduplication key is workspace, object, service and operation kind. Result carries epoch, document versions, request sequence, provider instance and configuration digest. Navigation additionally checks active context. Reject stale mutations in all cases. Pure cached results can be reused only on exact input equivalence. Preserve stale diagnostics as labeled history only.
- Cancel old work on edit, close, timeout or policy revocation. Poll at chunk boundaries, signal external protocols and ignore late replies. A cancel acknowledgement means no further visible results, not necessarily that a process has exited. Track reap separately. Never interrupt publication halfway.
- Use ownership transfer over shared mutation. Shared caches may lock one shard for bounded metadata only. No nested locks, callbacks, file I/O, waits or sends while holding locks. Foreground uses try-read with miss fallback. Release large last references on a cleanup lane when profiling shows destructor stalls. No self-join or synchronous worker→UI→worker cycles.
- Surface task errors by domain. Restart read-only services at most three times in a minute with 1/2/4 second delay, then open a circuit until explicit retry. No automatic replay of commands with effects. On shutdown revoke admission, cancel reads, checkpoint drafts, finish or record interrupted saves, flush receipts, terminate remaining supervised children and release leases. On timeout keep recovery material. Test cancellation under full queues, prior-epoch replies, pipe saturation and worker panic.
