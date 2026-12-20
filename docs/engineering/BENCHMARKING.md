# Running the Phase 04 tools

## Phase 11 graphics

Follow [rendering measurements](RENDERING.md) for the release executable, [Windows workload](../../benchmarks/render.ps1), frame boundaries and driver constraints. The desktop driver shares the Phase 04 statistics module. It keeps its raw output separate from CLI process results. Never feed presentation samples to CLI comparison.

## Phase 10 runtime

Build an isolated release target with `cargo build --release --locked --offline -p axiom-bench --features buffer`. Run `axiom-bench runtime` for 100, 1,000 and 10,000 jobs. Use `runtime smoke` for CI and `runtime stress` for 100,000. Preserve the AXIOM-RUNTIME 1 stream and require a final passed status. Keep failed runs. The 600 s deadline is checked between batches and samples. Individual waits have a 15 s guard. See [sampling, environment and interpretation](RUNTIME.md).

## Phase 08 document history

Build using the same optional buffer feature below. Run `axiom-bench history` for 100/1,000/10,000/100,000 independent one-byte groups on 10 KiB/100 KiB/1 MiB/10 MiB ASCII documents. Save the full AXIOM-HISTORY 1 stream and require a final passed status. The deadline is 600 seconds checked between samples and population steps. `smoke` limits scale to 100 groups. `stress` separately tests 100 groups on 100 MiB. `million` opts into one million groups on 10 KiB with elevated limits and potentially high resident memory. The million mode omits long jumps, full restore and disk writes. No network or user file inputs.

Use the same component sampling rules as cursors. Timed creation includes dispatch. A branch sample inserts after undo. Enumeration counts ordered children. Group undo uses eight steps, multicursor uses 100 carets. Round trips verify length and position. The restore oracle independently builds the expected text and compares the graph and active document. Commit includes encoding, file writes, truncation and sync_all on two new disposable local temp files with synthetic contents only. Skip disk above 10 MiB. The retained row reports groups, estimated graph bytes and image bytes. Compact reports groups, explicit rebase ns, reserialization ns and resulting bytes, one observation each. Throughput counts commands, traversed groups or typed characters as appropriate. See [measurements and limitations](HISTORY.md).

## Phase 07 command measurements

Run `cargo build --release --locked --offline -p axiom-bench --features buffer`, then `axiom-bench command` with optional `smoke` or `stress`. Save the full AXIOM-COMMAND 1 stream locally. Use the cursor sampler rules below and require final passed status. Deadline 120 seconds. Select 100 and 1,000 total registry entries by default, 100 for smoke, 10,000 for stress. Pad 53 real definitions with inert synthetic reservations. Labels ending in 100 report nanoseconds per batch of 100 calls. Throughput counts individual calls, whole sequences or inserted carets as appropriate.

Dispatch uses a fresh two-byte document per sample with setup outside the timer. Verify resulting ranges and length. Sequence and macro execute right then left. The multicursor case interleaves one x before each a and checks every byte. Use 1,000 samples except for multicursor (100), smoke (10) and one discarded warmup. See [contract, allocation probe and results](COMMANDS.md). No editor latency inference.

## Phase 06 cursor measurements

The [cursor workload](../../benchmarks/src/cursor.rs) reuses the buffer feature, monotonic sampler, platform metadata and nearest-rank statistics. [Commands and observations](CURSOR_ENGINE.md) describe release reproduction. AXIOM-CURSOR 1 is separate from CLI results. Each summary gives mixed_COUNT, document bytes, operation, n, median ns, p95 ns, p99 ns and aggregate units per second. Units are affected entries except for occurrences, which uses scanned bytes. The next raw_ns row retains every timed sample in order. Never feed this format to the CLI baseline reader.

Use a deterministic 32-byte row containing getUserName, a Kazakh letter, a modified ZWJ emoji and CRLF. The last row substitutes marker_case for the identifier. Evenly spaced cursors start in distinct earlier rows. Occurrences scan for the final marker. Standard sizes are 10 and 100 KiB, 1 and 10 MiB, with counts 1, 10, 100 and 1,000 when enough rows exist. Smoke uses 10 KiB with 1 and 10 entries. Stress uses 100 MiB and adds 10,000 entries. Each run has a 240 s sample-loop deadline. Large runs require explicit invocation and memory headroom.

One warm-up per cell. Time 1,000 single-entry operations, 100 at other counts except 10 at 10,000 entries. Full literal scans use 100 samples through 100 KiB, 10 at 1 MiB and 3 above. Normalization includes validating reversed input. Movement excludes fixture cloning. Insert and delete time application of a prepared plan, including successor carets. Remap measures an independent view. Check expected heads, restored selections and original bytes outside timed spans. These component figures exclude input dispatch, UI, history and presentation.

## Phase 04 CLI measurements

Phase 05 requires one provisioning step, `cargo fetch --locked`, before offline workspace builds. The optional [buffer measurements](TEXT_BUFFER.md) reuse fixture generation, process observations and statistics, with an independent output format. The following CLI-only instructions describe the Phase 04 workload.

The Rust-only `benchmarks/` package (`axiom-bench`) is a developer tool, not an application dependency. It launches only the sibling `axiom` binary. Use a trusted clean checkout and an unsynced native target directory. Never substitute a different executable. No network, administrator rights, external crates, external database, GUI, or OS configuration change is needed. Build both binaries together:

```text
cargo build --workspace --release --locked --offline --features bench-probe
```

Change to the directory containing those two binaries (normally `target/release`), then run the following; on Windows, use `.\axiom-bench.exe` instead of `./axiom-bench`. All output names must be new; the working directory must have space. Alternatively use absolute paths for the binaries and write to your own empty scratch directory.

```text
./axiom-bench run trial.tsv 10
./axiom-bench validate trial.tsv
./axiom-bench report trial.tsv
./axiom-bench baseline trial.tsv smoke-reference.tsv
./axiom-bench compare smoke-reference.tsv trial.tsv markdown
./axiom-bench fixture multilingual 10240 1901 example.txt
./axiom-bench fixture tree 20 1901 source-tree
```

`report` writes Markdown to stdout; `compare` writes versioned TSV by default or Markdown on request. The normal low-sample smoke comparison is **inconclusive by design**. Baseline storage is create-only, including in smoke mode; acceptance of a baseline is a separate [review decision](PERFORMANCE_REGRESSION_POLICY.md). No archive or result is published automatically. On shared CI only a small summary is logged; no laptop data is sent. A process failure, timeout, invalid result or missing expected resource metric fails the run. If interrupted, retain the initial interrupted result or reject a torn/incomplete file. Never baseline it.

## Scope and admission

One warm-up, 1–1,000 launches, 15 s cap per sample/observer and 90 s for the measurement loop. Setup and result writing are outside timed samples. A 250 ms or longer resource window follows in a separate process. Ctrl-C terminates the runner; the held child leaves on stdin EOF. Normal timeout kills and reaps the inspected child. A hard termination can interrupt output serialization or leave a short-lived platform observer until it exits; reject torn files. No generic descendant-tree or kernel-level memory enforcement is provided. Observers are fixed OS tools; no scripts from the workspace or arbitrary target command lines are executed at run time. Absolute memory limits on the OS process are not imposed; target is the known minimal CLI. No cache purge, service change, reboot or power-setting change. Do not substitute an editor that spawns helpers until tree supervision exists.

`fixture KIND SIZE SEED NEW_PATH [stress]` streams synthetic UTF-8. Choose `ascii`, `unicode`, `multilingual`, `emoji`, `combining`, `eol`, `long` (one line), `short`, `empty`, `source`, `nested`, or `tree`. Size is bytes except for tree (file count in shallow 100-file shards). A fixed 64-bit LCG selects tokens; fill the short final tail with spaces, never partial UTF-8. Default cap 10 MiB or 128 files. With explicit `stress`: at most 1 GiB or 10,000 files, 120 s deadline. Retain 128 MiB free disk after conservative admission; fail closed if free space cannot be determined. Buffer about 64 KiB, excluding OS buffers. Outputs belong to you; partial files after forced termination can be discarded in this new scratch location only. Never put generated data in source control. Use separate directories and hashes/manifests for comparisons.

## Canonical result schema v1

UTF-8, LF, no BOM, tab-delimited records, fixed header `AXIOM-PERF<TAB>1`. No control characters in field values. Status is passed/failed/blocked/interrupted (execution, not an editor budget). Next: sorted `meta key value` entries for the observed environment, revision/build, clock, feature, cache, dataset, workload, sample configuration, limits, and budget state. Build revision may differ from runtime checkout: embedded at compile time, with clean/dirty/unknown and a **non-security** FNV-1a binary fingerprint. Unknown or unavailable facts stay unknown. No host name, user, serial, MAC, absolute path, process list or source content is recorded. Then per metric in sorted order: all `sample metric unit unsigned-integer` rows in execution order, followed by `summary metric unit n min max median p95 p99`. Unreportable quantiles are `NA`, not zero. Missing unsupported metrics have no sample rows; see [method definitions](PERFORMANCE_METHODOLOGY.md). Strict reader rejects unknown units, impossible ordering, missing required rows, unsupported versions, wrong summaries, duplicates or noncanonical input. For analysis in non-Rust tools split on tabs; no proprietary service or bespoke JSON parser needed. Comparison is a separate `AXIOM-COMPARE 1` TSV with units, paired medians, absolute/percent changes and classification; do not edit raw runs to append a comparison.

Add timing workloads under their owning crate once an operation exists. Add a stable workload/version ID, unit/direction, resource limits, fixture provenance and correctness oracle before enabling a new runner; keep the schema reader and regression compatibility tests in sync. Micro/component targets are deferred; not placeholders for editor features. See [budgets](PERFORMANCE_BUDGETS.md), [profiling](PROFILING.md) and the [competitor protocol](COMPETITIVE_BENCHMARKS.md).
