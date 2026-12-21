# Storage decision and workload model

Phase 05 implemented the [buffer contract and measured workloads](../engineering/TEXT_BUFFER.md). [ADR 003](../adr/003.md) now selects Ropey. The original candidate analysis below records prior hypotheses. The actual editable limit is 128 MiB and the reduced-mode viewer remains future work.

Start with a persistent, copy-on-write UTF-8 rope. **Ropey 1.6.1 is the first validation candidate**, behind private concrete functions converting checked byte positions to scalar indices. [Ropey](https://docs.rs/ropey/1.6.1/ropey/struct.Rope.html) documents O(1) clone and indexed conversions. [Crop](https://docs.rs/crop/0.4.3/crop/struct.Rope.html) is the byte-oriented comparator. Validate optional UTF-16 support and invalid-offset behavior. Pin line semantics to LF breaks only, excluding CR immediately before LF from line content. Disable incompatible extra-break features or maintain a separate line index. No custom tree authorized.

|Representation|Local and dispersed edits|Sharing, Unicode, parsing and pressure|
|---|---|---|
|Flat UTF-8|Low overhead small reads, shifting suffix O(n) per remote insert|Copy on mutation with retained snapshots. Simple full-text test oracle.|
|Gap buffer|Cheap adjacent typing, distance-proportional gap moves between cursors|Two slices for parsing, extra indexing, expensive parallel snapshots without persistence.|
|Piece table|Append inserts, split descriptors. Linear scan without index.|Preserved originals help undo, many pieces and dead append data under churn.|
|Balanced piece tree|Logarithmic lookup with maintained subtree metrics|Persistent variant can share roots, needs fragmentation, compaction, boundary and metric tests.|
|Persistent rope|Chunk-local work and logarithmic paths, dispersed edits touch multiple paths|Bounded chunks suit parser callbacks. Snapshots retain old paths, Unicode across chunks still needs context.|
|Hybrid flat/rope or mapped windows|Possible small-file or huge-input savings|Two mutation semantics and promotion costs. Defer until measured. Use a distinct read-only viewer for oversized inputs.|

For n bytes, k normalized edits, b inserted bytes and d removed bytes, target O(k log k) ordering, O(k log n + b + d) application including copied inverse content, O(log n) seek plus O(output) streamed traversal and O(1) snapshot acquisition for an existing root. Measure actual slice, conversion, deletion and destructor costs. Do not claim constant-time history retention. Avoid per-keystroke flattening or full workspace catalog copies. A small catalog of open documents can initially use a copied list of shared handles, O(open documents) per publication. Track it separately and switch to path copying only after evidence.

Snapshots serve background readers through immutable chunk iterators. Retain changed roots under a shared byte budget, count pinned generations, evict expendable caches and oldest unpinned branches first, bound reader lifetime. Do not silently drop dirty data. If even the next operation cannot fit, reject it before mutation with export options. For reduced mode, bounded streaming reads from a checked file handle, validate identity between windows, carry UTF-8 and line boundary state, expose partial index and disable edits and whole-file analysis. Never assume a concurrently truncated mapping is safe.

**Decision test.** Compare exact output and retained revisions for the [validation traces](TESTING_STRATEGY.md). Choose Crop if it alone passes or materially reduces measured conversion cost and memory at equal correctness. If neither passes, inspect failure causes before considering piece trees. No memory or speed ranking has been observed.
