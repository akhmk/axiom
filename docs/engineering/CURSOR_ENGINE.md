# Phase 06 • logical cursor and selection engine

[Public module](../../crates/axiom-core/src/cursor/mod.rs) · [buffer contract](TEXT_BUFFER.md) · [editor architecture](../architecture/EDITOR_CORE.md)

## Interaction model

One SelectionSet belongs to one view and names exactly one Version (BufferId plus revision). Persistent document identity stays with the host. A view holds no text or root. Cloning the set copies only interaction metadata. An immutable Snapshot supplies reads. One mutable TextBuffer owner publishes edits. The application CLI remains independent.

A Cursor pairs a view-local SelectionId with an oriented Selection and an optional preferred Scalar column. Anchor and head each carry an absolute Byte and an Affinity. The half-open normalized range excludes the larger byte. Empty ranges are carets and EOF is legal even on empty input. Selection::new biases the lower edge left and upper edge right, with right-biased carets. Callers may choose each affinity. The set verifies every endpoint at admission. Split UTF-8, CRLF and extended graphemes fail. Never attach stale provider coordinates to a new snapshot.

- Supply one or more entries and a primary input index. Limit is configurable from 1 through MAX_EDITS (65,536), checked before merging. Entries sort by start, end and ID. Deduplicate coincident carets and union intersecting ranges, including carets at the start or inside. Exclusive ends and adjacent spans remain independent. A caret on a shared edge belongs to the span starting there.
- The primary ID wins any merge involving it. Otherwise the first sorted entry wins. The surviving orientation determines direction, with a winning caret expanding forward. A changed union gets outward biases and loses its preferred column. Exact ties retain the winner's endpoints. Normalization is idempotent. Independent replacements use canonical order. Duplicate or overlapping requests become one editing target before payload assignment.
- Movement, reversal, collapse, skip and remapping keep surviving IDs. Add allocates a fresh ID. Remove selects the following neighbor or the preceding one at EOF when necessary. Removing the last entry fails. Clear-secondary and select-all retain the primary. Replacement, logical columns and all-occurrence selection create fresh IDs. Removing the latest entry uses the highest surviving ID.
- Query cursors, primary, version and ranges directly for headless adapters. A structural provider can call replace with its originating snapshot. The host must also check document identity and request freshness. No syntax or semantic validity follows from a range.

## Navigation

[Motion](../../crates/axiom-core/src/cursor/navigate.rs) starts at the head. Count must be positive. At document and vertical limits further steps stop. Extension keeps the exact anchor while the head crosses it. Non-extension moves from the head and collapses there. Explicit collapse chooses anchor, head, start or end. Reverse swaps both endpoints. Operations apply to all entries on the same immutable snapshot, then normalize once.

- Left and right follow logical extended grapheme boundaries, including CRLF. Line start and end exclude the terminator. Select-lines includes it, preserving a final empty line. Nonblank scans whitespace from the requested edge. On a whitespace-only line the forward scan from the beginning reaches the end and the reverse scan reaches the beginning.
- Vertical travel remembers the starting zero-based scalar column. Tabs count as one scalar. Short lines clip to content end. A column inside a grapheme resolves to its preceding edge. The goal survives vertical travel and clears on other motion or editing. Exact Motion::To rejects invalid columns and cluster interiors. Logical columns expand to one clipped span per row, with the head row primary. No virtual space.
- Word motion visits adjacent token edges including spaces, punctuation and symbols. WordStart, WordEnd and select-word use the right token at a seam and the last token at EOF. Natural groups alphanumerics and internal straight or curved apostrophes. Identifier adds caller-specified joiners such as underscore and optionally hyphen. Subword groups specified separators and splits lower-to-upper, numeric transitions and the final capital of an acronym before lowercase (`HTTP|Request`, `parse|JSON|Response`). Policies classify the first scalar in each grapheme. Punctuation includes ASCII and a small explicit set of common Unicode marks. Other symbols form runs. These deterministic heuristics omit locale dictionaries, full Unicode word breaking and programming-language grammars.
- A future layout provider can use move_with to supply per-entry Boundary tokens from the correct snapshot and keep its own layout generation and preferred x. Providers must be pure. Wrapped lines, bidi display movement, visual rectangles, tab expansion, shaping, IME, screen readers and graphical input await their owners. Counts, motions, ranges and plans can compose without a mode grammar, registry, or history engine.

## Search, planning and publication

[Occurrences](../../crates/axiom-core/src/cursor/occurrence.rs) stream KMP over snapshot chunks. Default matching is exact and case sensitive. Optional ASCII case folding leaves non-ASCII bytes exact. No normalization or general Unicode case folding. Both ends must be grapheme edges. Whole-word mode requires token edges under the requested policy. Leftmost valid nonoverlapping hits define the order even for backward search. Add or skip searches from the primary end forward or start backward, excluding intersecting selections. Wrap is opt-in. Add makes the new entry primary. All replaces the set, choosing the old primary span if present or the first hit. No match returns false unchanged. Empty literals fail. Exceeding the result cap rejects the entire operation.

[EditingPlan](../../crates/axiom-core/src/cursor/plan.rs) borrows UTF-8 payloads. Capture the selection set, prepare original-coordinate replacements and coalesce intersecting deletion requests. Delete affects selected text only. Erase and EraseWord expand carets in the requested direction. Each requires one payload per canonical entry. Admission checks counts, aggregate insertion and final size. Validate the complete view state and buffer Version again on apply. Equivalent view clones carry equivalent preconditions. Host context or authority checks stay external.

The existing Phase 05 writer stages the batch on a private shared root. It computes the successor set before publishing either result. The initiating view collapses each entry at its own replacement end in result coordinates, resolving new CRLF and grapheme interiors rightward. This preserves the first end at adjacent replacements where right-biased mapping of the old seam would cross the second edit. Equal bytes leave the revision unchanged even if a selection collapses. Returned errors preserve text and view. Rust allocation failure may still abort.

For another view, retain the exact before snapshot, apply once, then remap with the before and after snapshots and returned ChangeSet. Map anchor and head separately by affinity, resolve cluster seams outward and normalize. A missing link or wrong stamp fails. Replay known transitions in order or explicitly reacquire a checked set. There is no stale-coordinate retry. Keep the plan's before metadata and paired roots under host retention budgets if later history needs them. Disk save, command execution, multi-document transactions and undo are separate.

## Costs and limits

For k entries and n bytes, normalization costs O(k log k). Replacement and addition include checked grapheme admission. Finding and removing an ID costs O(k). A point query costs O(log n) plus Unicode context. Counted navigation adds visited graphemes and normalization. Vertical movement uses indexed scalar conversions. Planning uses O(k log k) plus directional scans and O(k) metadata. Application adds [buffer costs](TEXT_BUFFER.md), endpoint checks and normalization. External remapping through d changes adds O(k (log d + log n)) plus grapheme context.

Literal scanning costs O(n + pattern bytes) plus endpoint checks, O(log k) exclusion checks per eligible directional hit and normalization of accepted results. A search may traverse the whole document. Pattern size is capped at 1 MiB, joiner or separator strings at 128 bytes. Repeated motions and word or blank scans share 1,048,576 step charges per call. Literal matching has the same cap on candidate edge checks. Limit failures preserve the set. These are work counters, not wall-clock limits. Very long regional indicator or combining runs can require repeated long-context segmentation. Large searches and transformations require bounded background work and revision revalidation by a future host.

No new workspace dependencies, execution rights, I/O or unsafe code. Error variants contain positions, stamps or failure categories. Plans omit Debug to avoid exposing borrowed text. The core handles untrusted input without executing or logging it. See the [threat review](../security/THREAT_MODEL.md).

## Verification and reproduction

- Run locked workspace tests for [interaction regressions](../../crates/axiom-core/tests/cursor.rs) and [flat model](../../crates/axiom-core/tests/cursor_model.rs). Seed 6006 drives two 256-case properties. The reference uses flat grapheme indices, pairwise unions, forward assembly and independent external replacement projection. Compare after each transition and test invalid requests and stale plans.
- Run `cargo test --release --locked --offline -p axiom-core --test cursor_model extreme -- --ignored --exact` and repeat with `fuzz_cursor` for seed 6060. Run the [Phase 05 Unicode and admission checks](TEXT_BUFFER.md) separately.
- Follow the [isolated diagnostic instructions](../../experiments/phase-05/README.md) with [Phase 06 allocations](../../experiments/phase-06/allocations.rs) or [Phase 06 fuzzing](../../experiments/phase-06/fuzz.rs) as main. For fuzzing copy cursor_model.rs beside main instead of differential.rs. Use seed 6060 and max_len 192, retaining the other limits. The target takes up to 16 blocks of 12 bytes. Keep corpora and logs outside the repository.
- Build `cargo build --release --locked --offline -p axiom-bench --features buffer`. Run `axiom-bench cursor smoke`, `axiom-bench cursor` and opt-in `axiom-bench cursor stress` separately. Keep raw AXIOM-CURSOR 1 output and require the final passed status. See [sampling and units](BENCHMARKING.md).

## Local observations · 2026-12-19

Windows 11 build 26300, i5-12450H, 8 cores / 12 logical CPUs, about 16 GiB RAM, x64 MSVC Rust 1.100.1 release. Measured development builds from c5386d2 using the same runner, before (A) and after (B) the forward ASCII scan in 6edaa5a. Four paired standard sessions AB, BA, BA, AB with child affinity mask 1 after launch. No power, thermal or background control. The separate stress process had default affinity. Raw samples stayed local. Recalculated medians and reported tails from the raw rows.

For 1 MiB the cells below show B's range of session medians in µs. A single value means identical reported medians.

| Cursors | Grapheme right | Identifier | Down | Insert | Delete | Remap |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 0.1 | 0.3 | 0.7 | 1.0 | 1.2–1.3 | 0.2 |
| 10 | 0.9 | 2.3 | 10.8–11.2 | 9.7–9.8 | 11.8–12.2 | 2.2–2.4 |
| 100 | 9–10 | 22.8–23.2 | 141.65–144.75 | 105.3–107.55 | 126.8–129.85 | 29.5–30.4 |
| 1,000 | 117.3–119.2 | 234.15–389.35 | 1,598.65–2,062.65 | 1,163.65–1,422.8 | 1,384.75–1,574.4 | 337.3–397.5 |

At 1,000 cursors the largest B session p95 in µs was 205.3 for right, 712.4 for identifier, 4,122.6 for down, 2,980.7 for insertion, 3,158.3 for deletion and 1,029.7 for remapping. In the second pair B's single-cursor insert p50/p95/p99 was 1.0/1.1/1.7 µs. Small timings approach clock resolution.

Repeated tree lookups dominated forward identifier scans. Walking adjacent ASCII pairs within a leaf, except CRLF, preserves the contextual fallback. A's identifier medians at 1,000 entries were 6,388.85–7,035.9 µs. Subword medians moved from 1,831.25–2,185.55 to 114.9–188.35 µs. No claim for arbitrary languages or reverse scans. The first two pairs showed over 5% increases in 10 KiB remap and delete at 100 entries and 10 MiB normalization and right at 1,000. Two extra pairs did not confirm a consistent increase. No accepted baseline.

100 MiB with 10,000 entries had medians in ms of 8.06 for normalization, 8.28 for right, 42.60 for down, 0.12 for planning, 48.13 for insertion, 65.72 for deletion and 13.92 for remapping. Scanning for the last marker took 279.95 ms median. Too few samples for tails. Extreme edits already exceed the [16 ms planning envelope](../architecture/PERFORMANCE_BUDGETS.md) at the median. Keep them off a future input path until bounded scheduling or further optimization is validated. No whole-editor latency or other platform measurements.

The isolated allocation probe reported 56 bytes per inline Cursor including a 32-byte Selection, 64 per set header and 112 per plan header. With one cursor per 13-byte row, admitting 1/1,000/10,000 entries requested 56/56,000/560,000 heap bytes. Movement and remapping each requested one same-sized vector for atomic replacement. Planning requested 136 bytes per entry including 40 temporary bytes. Finding all User hits at 10,000 rows requested 1,084,384 bytes including growth. Selecting a whole 100 MiB root requested zero heap bytes. These counts exclude allocator overhead and differ from peak process memory.

The extreme test accepted 65,536 deletions and rejected one excess entry and an oversized aggregate insertion. Seed 6060 replayed 10,000 histories in 2.78 s. The final isolated libFuzzer campaign completed 34,937 inputs in 61 s, no failure, peak reported RSS 33 MiB. Feedback grew from 718 to 1,267 across the instrumented binary. The mutation length limit reached only 33 bytes of the 192 cap. This bounded run includes word-motion symmetry checks. An earlier target without them completed 167,133 inputs in 61 s. Neither run enabled a memory sanitizer.
