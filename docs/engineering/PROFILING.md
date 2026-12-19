# Local profiling playbook

Profiling answers where time or memory went; benchmark the ordinary release build to decide whether a change helped. Use a synthetic local fixture, pin the workload, and first capture a baseline without a profiler. A single AXIOM CLI invocation can be shorter than the profiler sampling interval. Gather enough repetitions under identical conditions or use a deliberate supported longer workload; do not label profile startup overhead as editor latency.

```text
cargo build --workspace --profile profiling --locked
```

The `profiling` profile inherits release optimizations and adds line tables. Keep executable and corresponding symbols together. If a diagnostic requires richer symbols or different unwind settings, use a local override, record it and save that trace as a separate lane. Neither traces nor profiling settings are release evidence by themselves. Keep outputs under the ignored `benchmark-results/` directory; create it before running the platform commands.

| Platform | Start here | Additional diagnosis |
|---|---|---|
| Windows | Windows Performance Recorder (WPR) records ETW; Windows Performance Analyzer (WPA) reads traces. Both executables were found in the Phase 04 Windows environment, but no ETW trace was collected. | Filter WPA by the application lifetime, CPU Usage, context switches and disk I/O; attribute helpers separately. Use GPUView or a GPU-vendor profiler only after real rendering exists. |
| Linux | `perf stat` for supported process-scoped counters; `perf record` and `perf report` for sampled stacks. | `heaptrack`, Valgrind Massif or Callgrind are optional local diagnostic tools. They materially perturb execution and are not wall-clock authorities. |
| macOS | Use Instruments Time Profiler or `xcrun xctrace` from matching Xcode tooling. | Allocations for memory, System Trace for scheduling, and Metal System Trace for later rendering. Protect trace output and target only the synthetic workload. |

## Reproduce a diagnostic

**Windows:** check available profiles with `wpr -profiles`. When permitted and no other capture is active, run `wpr -start CPU`, execute `target\profiling\axiom.exe --version` or a documented longer workload, then `wpr -stop benchmark-results\axiom-cpu.etl`. Open in WPA and filter to the measured executable. On an interrupted run, use `wpr -cancel` only for your own recorder session. Keep recordings short. ETW collectors can require elevation and record unrelated processes/paths. Do not start a capture without authorization when that scope or elevation would be needed. See [WPR command-line options](https://learn.microsoft.com/windows-hardware/test/wpt/wpr-command-line-options).

**Linux:** `perf stat -e task-clock,context-switches -- ./target/profiling/axiom --version` reports process counters supported by the host. For a longer workload try `perf record -g -o benchmark-results/axiom.perf.data -- ./target/profiling/axiom --version` with the workload invocation substituted; inspect with `perf report -i benchmark-results/axiom.perf.data`. If kernel policy/permissions block counters, record them as unavailable; do not change `perf_event_paranoid`, grant capabilities or profile system-wide for ordinary benchmarking. See [kernel perf security guidance](https://www.kernel.org/doc/html/latest/admin-guide/perf-security.html).

**macOS:** confirm the template with `xcrun xctrace list templates`; example `xcrun xctrace record --template 'Time Profiler' --time-limit 10s --output benchmark-results/axiom.trace --launch -- ./target/profiling/axiom --version`. The platform may prompt for developer-tools access. Do not change macOS privacy or system security settings to force a capture; mark unavailable if access is missing. Open the trace in Instruments.

[Flamegraph](https://github.com/flamegraph-rs/flamegraph) is an optional renderer around platform stack collectors, not an AXIOM dependency. Document tool versions, overhead, privileges, sampling frequency, omitted counters, build and fixture identities. Profiling may capture command arguments, paths, local usernames, process names and memory or trace contents; keep captures local, review and sanitize before any authorized sharing. No benchmark requires elevated privileges, flamegraphs, or global tool installation.
