# Phase 05 • axiom-core

## Contract

[ADR 003](../adr/003.md) selects private Ropey 1.6.1 with only simd enabled for LF metrics. unicode-segmentation 1.14.0 supplies extended grapheme rules. proptest 1.11.0 is test-only. See [API](../../crates/axiom-core/src/lib.rs) and run `cargo doc -p axiom-core --no-deps --locked`.

- One owner writes via &mut TextBuffer. new, from_text, from_bytes and from_reader return a process-local BufferId through Version, revision zero. Persistent document identity belongs to the workspace. view borrows the current Snapshot. snapshot clones an immutable Send + Sync root. No callbacks, OS, locks around the writer, network or runtime. Readers keep old roots alive independently. Drop stale work and bound retained history at the consumer.
- Bytes and streams require strict UTF-8. Preserve NUL, literal U+FEFF, Unicode spelling and mixed terminators. File adapters handle transport BOM and other encodings. Streaming retries Interrupted, carries incomplete scalars in 8 KiB scratch and returns an error without publishing on malformed or incomplete input. Caller bounds blocking time. Errors expose offsets, units or error kinds without text.
- [Snapshot](../../crates/axiom-core/src/snapshot.rs) provides chunks, borrowed TextSlice, lines, line and conversions. All offsets zero-based, ranges half-open, EOF valid. LF ends a line, preceding CR belongs to that terminator, standalone CR is content. Count LF plus one even when empty. lines includes terminators and final empty line when applicable. line optionally excludes endings.
- check rejects invalid UTF-8 boundaries and CRLF interiors. Byte maps to Scalar or Utf16 globally and Position with Line and typed column locally. Inverse conversions reject surrogate interiors, invalid lines, columns past content end and overflow. No clamping. Edits may split graphemes. Use boundary, next_grapheme and previous_grapheme with snapshot stamps for navigation. These use context across leaves and say nothing about screen width.
- [Edits](../../crates/axiom-core/src/edit.rs) require the exact base Version including identity. insert, append, delete and replace use apply_edits. Check every original range, discard empty insertions, sort by start, reject shared starts and intersections including duplicate nonempty edits. Adjacent ranges and an insertion at the exclusive end are valid. Only after checking overlaps, omit byte-identical replacements from both the change list and tree updates. Stage right to left on a shared clone and publish once. Equal final bytes return empty changes. Otherwise advance exactly once. All returned errors including exhausted counters preserve the original state. Atomicity ends at in-memory publication.
- ChangeSet owns ordered metadata only. Keep both snapshots for replay. Each Change gives old and new byte spans (widths give removed and inserted lengths) and half-open touched line ranges including endpoint rows. Read deletions with base.slice and additions with inserted on the result. Raw result endpoints can bisect newly formed CRLF. Future inverse edits and protocol deltas must expand such seams to complete terminators and include the adjoining bytes. Map valid base anchors with both stamped snapshots. At a start or inside use Affinity to choose the left or right replacement edge. Exclusive ends follow the replacement unless another edit starts there. Resolve CRLF interiors outward by bias. Unaffected positions shift by cumulative delta.
- Phase 06 can consume boundaries and map. Phase 07 supplies original-coordinate batches, 08 retains inverse payloads separately, 09 streams chunks. Phases 16/17 can derive parser points and protocol positions from paired roots. Phases 23/25 must revalidate plans and coordinate multi-document publication externally.

## Resource envelope

Construction O(n), shared clone and length O(1), point lookup and coordinate conversions O(log n), iteration proportional to visited output after seek. Grapheme navigation can inspect arbitrarily long context with logarithmic seeks per chunk. Avoid repeated rescans of pathological runs. For k edits expect O(k log k + k log n + inserted + removed), O(k) metadata plus copy-on-write paths and payload. Opposing size changes with equal total length may require O(n) equality comparison. Mapping O(log k + log n).

Reject above 65,536 edits, 128 MiB aggregate insertion or 128 MiB final text. Staging may transiently span 256 MiB plus tree, caller data and retained versions. Limits bound arithmetic on desktop targets. They do not guarantee physical memory. Rust or dependency allocation failure can abort. Old snapshots can retain entire deleted documents. No implicit eviction. Never log input. No unsafe code added to AXIOM. Review transitive updates with cargo deny and rerun conformance.

## Initial evidence and reproduction • 2026-12-19

Run [E1](../../experiments/phase-05/compare.rs) as src/main.rs in a disposable Rust 2024 binary with ropey =1.6.1 as above and crop =0.4.3 with utf16-metric. Run release without arguments for 10,000 seeded 100-operation histories against String with retained roots. Both passed. Run separately with ropey or crop for 100 MiB and 10,000 replacements, 64 retained roots. One run each took 47,332 and 50,073 µs for edits with sampled process working sets peaking at 231,112,704 and 222,740,480 bytes respectively including source. Prefer Ropey's verified scalar and UTF-16 adapters. One pair cannot establish a speed advantage.

Run locked workspace tests for four 256-case shrinking properties (seed 1901), including independent forward String replay. Set AXIOM_GRAPHEME_TEST to the [Unicode 18 data](https://www.unicode.org/Public/18.0.0/ucd/auxiliary/GraphemeBreakTest.txt) with SHA256 B0CF047EE94485BBDC846DE2B902F5F8A815F6B674F9D04223CDDADD91C9DF31.

```text
cargo test --release -p axiom-core --locked --test contracts uax29 -- --ignored --exact --nocapture
cargo test --release -p axiom-core --locked --test contracts payload_limit -- --ignored --exact
cargo test --release -p axiom-core --locked --test differential fuzz_sequences -- --ignored --exact
cargo build --release --locked -p axiom-bench --features buffer
axiom-bench buffer
axiom-bench buffer stress
axiom-bench buffer memory
```

Use the built release binary. Opt-in tests passed 853 Unicode cases with shifted prefixes, the 128 MiB limit and one excess byte, and 10,000 generated sequences of 1–100 operations with arbitrary input and invalid edits in 5.77 s (seed 5005). This is bounded property fuzzing without coverage guidance or sanitizers.

Clean 99ec46b, Windows 11 x64 MSVC, i5-12450H, 12 logical CPUs, ~16 GiB, Rust 1.100.1 release. Phase 04 fixtures, seed 1901, one warmup, nearest rank, 180 s loop cap. Keep AXIOM-BUFFER 1 TSV including raw_ns locally and require final passed status. Power, temperature and background activity uncontrolled. All three runs passed. Selected random insert times in µs follow.

| Input | Samples | Median | p95 | p99 |
|---|---:|---:|---:|---:|
| ASCII 1 KiB | 1000 | 1.1 | 1.7 | 1.9 |
| ASCII 10 KiB | 1000 | 1.7 | 2.7 | 3.8 |
| ASCII 100 KiB | 1000 | 1.9 | 2.6 | 5.8 |
| ASCII 1 MiB | 100 | 4.8 | 44.3 | — |
| ASCII 10 MiB | 100 | 3.6 | 5.3 | — |
| ASCII 100 MiB | 100 | 6.3 | 7.6 | — |
| Short lines 100 MiB | 100 | 4.45 | 5.2 | — |
| Single line 100 MiB | 100 | 5.6 | 7 | — |
| Multilingual 100 MiB | 100 | 7.7 | 10.2 | — |

Multilingual 100 MiB median/p95 µs (100 samples) for front insert 2.8/3.6, end insert 5.85/6.2, random delete 3.1/4.7, end delete 3.4/3.8, replace 4.5/6, batch up to 32 insertions 141.15/207.5, line 1.7/3.8, byte 0.5/0.6, UTF-16 round trip 2.8/4.1 and grapheme 0.4/0.6. Snapshot and clone 0.1/0.1 sit near timer resolution including zero samples. Retained edits median 4.6 µs (63). Three-sample medians in ms for construction 202.7912 (aggregate 594 MB/s), chunk length iteration 3.8228, 1 MiB paste 0.5608 and removal 0.0505. Chunk traversal excludes byte processing.

Profiling by timed operation motivated direct line metrics instead of redundant slices and conversions. Before/after UTF-16 medians in µs on short lines 6.85→2.55 and single line 2.4→1.9. Reversed execution order yielded 10.3→2.5 and 8.7→1.9 respectively, but multilingual changed from 4.15→2.8 to 4.8→7.5. Exploratory development builds and noise preclude a general speed claim. Repeat on controlled hardware including the 1 MiB tail. No application [budget](PERFORMANCE_BUDGETS.md) certified.

Memory run process private commit in bytes, including allocator and harness overhead, measured at checkpoints. Empty 901,120, small 888,832, 100 MiB 126,324,736, after 4,096 random λ insertions with 64 roots 148,332,544, batch 148,598,784, after deletion with roots 148,598,784, after release 2,306,048. Peak working set 149,180,416. Owner and snapshot each 24 bytes inline. Leaf capacity grew from 104,857,992 to 108,821,544 for 104,865,792 live bytes after edits. A 4,096-change batch needs 256 KiB of delta records and 32 KiB of ordering references before capacity slack and tree storage. Process counters cannot resolve exact temporary allocation counts or small-object cost. No allocator tracing, 1 GiB admission, cross-platform performance claim or editor comparison.

## PR #5 audit • 2026-12-19

Compared the Phase 05 brief with a46f14a. The production API and dependency direction stay unchanged. [Contracts](../../crates/axiom-core/tests/contracts.rs) now exercise adjacent replacements that form CRLF and the overlap rule for byte-identical replacements. [Differential replay](../../crates/axiom-core/tests/differential.rs) also checks both touched line spans by counting LF in the flat histories. The pinned file hash above and all 853 cases were verified. The admission test passed at 128 MiB and rejected one extra byte.

Reviewed untrusted input handling, arithmetic, ownership and resource bounds. Validated disjoint spans bound total removal by the base size. Base plus admitted insertions bounds intermediate offsets by 256 MiB on supported 64-bit targets. External columns use checked addition. Version exhaustion, conflicts and invalid input leave the published root intact. Equal-length replacement checks still read the affected bytes. Long grapheme context, indefinitely interrupted readers, allocator failure and consumers pinning old roots remain resource risks. No new production effects, dependencies or unsafe code.

### Allocation profile

[Isolated probes and reproduction](../../experiments/phase-05/README.md) used Windows 11 build 26300, x64 MSVC, Rust 1.100.1 release. A mixed batch replaced 1 MiB of ASCII with identical bytes and appended one byte. Previously the delta omitted the unchanged range but staging removed and reinserted it. Filtering after conflict checks reduced allocation calls from 1,177 to 7 and requested bytes from 1,202,512 to 4,240. Reserving exactly the effective change count reduced single-edit delta storage from 256 to 64 bytes. Globally cancelling batches also release their unused delta capacity.

| Synthetic input | Construction calls / bytes requested | Middle λ insertion calls / bytes requested |
|---|---:|---:|
| Empty | 1 / 1,024 | 3 / 1,096 |
| 1 KiB | 4 / 4,096 | 4 / 2,120 |
| 1 MiB | 1,163 / 1,190,912 | 7 / 5,192 |
| 100 MiB | 116,251 / 119,040,064 | 9 / 7,240 |

Snapshot and clone each requested zero heap bytes in all four cases. Releasing both old handles after the 100 MiB edit freed 6,144 bytes. On 1 MiB with a retained root, 32 and 4,096 dispersed insertions requested 108,800 and 2,577,408 bytes respectively, including 256 and 32,768 temporary ordering bytes released during apply. Reallocation counts fell from 3 and 10 to zero. These are allocator requests from one instrumented run per build. The candidate also passed the ordinary memory workload, which now samples scalar positions to avoid splitting earlier λ insertions.

### Fuzzing

Seed 5005 passed 10,000 shrinking-test histories in 3.52 s. A separate libFuzzer run from an empty corpus executed 139,389 inputs in 61 s without a mismatch, panic or timeout. Peak reported RSS was 32 MiB. Coverage feedback rose from 290 to 936 across the instrumented binary including dependencies. The mutation length limit reached 177 of the configured 600 bytes. This run had no memory sanitizer, exhaustive coverage or long-duration guarantee.

### Timing follow-up

Same Windows laptop and release settings, seed 1901, one warm-up per cell. Four paired standard sessions in AB, BA, BA, AB order compared A (a46f14a core) with B (audit changes). Both used the updated runner. The first series showed higher ASCII 1 MiB byte lookup and large deletion medians in all four pairs. The deletion case had only three samples and reused the mixed batch tree. We retained those results, isolated the mixed batch in its own buffer and repeated all pairs with 1,000 point samples and 100 large edits on 1 MiB. A used a Git archive with the updated runner (unknown embedded revision), B a working tree build. Power, thermals and background activity were uncontrolled.

Ranges across the four repeat sessions in µs follow. The mixed batch checks an identical full-range replacement plus one appended byte, 100 samples per session.

| 1 MiB workload | A median | B median | B p95 |
|---|---:|---:|---:|
| ASCII mixed batch | 684.2–1,352.45 | 89.3–136.45 | 129.1–226.5 |
| Multilingual mixed batch | 594.75–1,404.4 | 108.25–335.85 | 179.8–460.2 |
| ASCII delete 1 MiB | 44.15–102.35 | 43.9–130 | 52.8–222 |

The two initial slowdowns did not recur consistently. Large deletion was slower in two pairs and faster in two. The byte lookup path is unchanged. ASCII random insertion on B had medians 2.9–6.5 µs, p95 4.5–8.5 and p99 7.4–13.9. The previous 44.3 µs p95 did not recur. A controlled repeat remains necessary for a regression verdict. No accepted baseline or editor budget follows from these runs.

All 100 MiB stress runs passed their correctness checks. In two unpinned comparisons (BA, AB), ASCII random insertion medians were 4.6/5.1 µs on A and 10.75/5.4 on B. Unchanged construction and read paths also varied substantially. We repeated in AB, BA order with process affinity mask 1 on each child after launch. Selected medians and p95 in µs, 100 samples per session, follow.

| 100 MiB workload | A medians | B medians | B p95 |
|---|---:|---:|---:|
| ASCII random insertion | 4.9 / 5.1 | 4.85 / 4.75 | 6.1 / 6.0 |
| ASCII random deletion | 2.8 / 2.7 | 2.7 / 2.7 | 2.9 / 3.0 |
| Multilingual random insertion | 4.65 / 4.8 | 4.8 / 4.9 | 5.8 / 6.9 |
| Single-line random insertion | 5.2 / 5.0 | 4.9 / 5.2 | 6.0 / 6.9 |

The ASCII insertion signal did not persist with affinity. One remaining signal needs more samples. On short lines the 1 MiB paste medians rose from 276.3/299.2 to 291.4/451.7 µs with affinity, but fell in both unpinned comparisons. Each median uses just three samples. Retain this for controlled investigation. In the separate memory run private commit was 148,553,728 bytes after deleting with 64 roots held and 2,236,416 after release.
