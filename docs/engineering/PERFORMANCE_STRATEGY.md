# Reproducible performance protocol v0.1

**No measurements of AXIOM or competitors were made.** All numbers below are proposed targets. External context only: the high-speed-camera comparisons in [x2](../research/SOURCES.md) combine hardware, OS and display. Typometer [p10] illustrates software-assisted observation. Neither supplies a transferable current ranking. A published comparison needs working per-platform drivers and archived raw traces. Those are future engineering work.

## Locked comparison

- Run each pair on the same physical device, OS build, display at fixed 60 Hz, 1920×1080, 100% scaling, same monospaced font and size, 120×40 visible text cells, no animation, wrap off, same cursor position and visible panels. Record actual deviations. Separate OS results. Primary proposed lane is the inspected i5 laptop, 16 GB class, local unsynced SSD if verified, forced Intel GPU and AC power. Keep discrete GPU and 120 Hz experiments separate.
- Record BIOS, CPU, core policy, RAM/free memory, drive model and filesystem, GPU/driver, thermal state, power mode, display, input hardware, locale, AV policy, OS updates, background activity and network. Keep security protections enabled. Stabilize idle for 60 s. Discard only predeclared infrastructure failures with reason and rerun both pair members. Never discard slow valid runs.
- Pin binary version, channel, digest, launch arguments, workspace commit and fixture hashes, environment, editor settings, language/compiler and adapter versions, cache state, driver commit and profile manifest. Exclude first-run dialogs with a prepared profile. Separate installation/onboarding. Block updates and unrelated network uniformly in the offline lane. No personal profiles or repositories.
- Profiles are **bare** (no optional extensions, AI, VCS or indexing where configurable), **Rust** (same rust-analyzer, toolchain, build flags and preloaded offline deps), **extended** (same functional formatter, lint and navigation tasks), **agent** (deterministic local replay, no inference). Compare only equivalent capabilities. Track immutable built-ins. Include terminal emulator for TUI, child processes, brokers and remote server resources in separate attributed totals.
- Cold = reboot between trials with prebuilt clean profile, no project caches and no fixture reads after reboot before timing. Record OS prefetch, do not claim empty hardware caches. Warm = run once through readiness, exit all processes, keep OS and project caches, restart. Separate resident reopen. Rotate pairs using seeded shuffled blocks, seed 1901, alternate AB and BA. Reinitialize modified files before conditioning. Use local space outside OneDrive.

## Deterministic fixture recipe

Documentation-only Node example for future runners. Save externally as fixture.cjs and run once with Node 24 in a fresh scratch directory using `node fixture.cjs`. It refuses an existing target. Record SHA-256 of a sorted manifest including paths and bytes. Manifest generation precedes cache conditioning.

```js
const fs = require("node:fs")
fs.mkdirSync("fixture")
process.chdir("fixture")
for (const mib of [1, 100, 1024]) {
  const block = Buffer.from(("a".repeat(127)+"\n").repeat(8192))
  const fd = fs.openSync(mib+".txt","wx")
  for (let n=0;n<mib;n++) fs.writeFileSync(fd,block)
  fs.closeSync(fd)
}
fs.writeFileSync("long.txt","x".repeat(8*1024*1024))
fs.writeFileSync("mixed.txt","e\u0301 👩🏽‍💻 العربية 日本語\r\n".repeat(10000))
fs.mkdirSync("tree")
for(let i=0;i<10000;i++) {
  const row=(i%100===0?"AX_NEEDLE":"no_result")+"\n"
  fs.writeFileSync("tree/f"+String(i).padStart(5,"0")+".txt",row.padEnd(4096,"x"))
}
fs.mkdirSync("rust/src",{recursive:true})
fs.writeFileSync("rust/Cargo.toml",'[package]\nname="axbench"\nversion="0.1.0"\nedition="2021"\n')
let mods=""
for(let i=0;i<500;i++){
  mods+="pub mod m"+i+";\n"
  let src=""
  for(let j=0;j<100;j++) src+="pub fn f"+j+"()->usize{"+(i+j)+"}\n"
  fs.writeFileSync("rust/src/m"+i+".rs",src)
}
fs.writeFileSync("rust/src/lib.rs",mods+"pub fn probe()->usize{m499::f99()}\n")
```

Expect 100 matching files, 50,000 generated functions plus probe, and 819,200 LF bytes in 100.txt. Add a pinned real multi-crate open-source corpus with redistribution review as a separate lane before generalizing.

## Instrumentation and provisional budgets

Times below are milliseconds unless stated. Percentiles are per device, workload and profile. Use monotonic clocks and match event IDs. Collect OS process and compositor traces (ETW on Windows, Instruments on macOS, perf and compositor events on Linux where supported). Calibrate observer overhead with tracing off. Do not mix internal timestamps with photons.

|Metric and exact scope|Initial AXIOM gate|
|---|---|
|Bare startup, request to first nonblank presented content of 1.txt|Cold median ≤500, warm ≤150|
|First usable frame, same start to first presented correct sentinel edit and accepted undo command|Cold median ≤800, warm ≤250, warm p95 ≤400|
|Input to visible glyph, bare and Rust, 10 events/s alternating insert and backspace mid-viewport|External p50 ≤35, p95 ≤55, p99 ≤85. Internal event receipt to render submission p95 ≤8|
|Frame pacing during 60 s continuous scroll at 20 lines/s|CPU preparation p95 ≤8, presented interval p99 ≤34, report missed refreshes|
|Idle memory, entire bare process tree after 60 s settling, sample 120 s|Median private resident total ≤150 MiB. Also report working set and shared accounting|
|Peak memory, bare 100.txt open plus 100 alternating end and middle edits|Peak private committed ≤550 MiB, sample 20 Hz plus OS high-water mark|
|Idle CPU over same idle window|Mean ≤0.5% of one logical core, report wakeups and GPU utilization|
|Large file open, warm open command to first correct navigable viewport|100 MiB p95 ≤750, 1 GiB reduced mode ≤3 s. Report full readiness separately|
|Large edits at start, middle, end, 100 MiB including undo|Input to submission p95 ≤16. Long-line case p95 ≤50. No hidden truncation|
|Literal case-sensitive AX_NEEDLE on tree, no ignore files|Warm query submit to first visible hit p95 ≤100, all 100 p95 ≤500. Also measure cold, zero-hit and cancellation|
|Incremental syntax, one-digit change inside m250.rs to updated tree available|p95 ≤10, compare tree with full parse|
|Indexing, fresh Rust project to 20 successful predefined symbol lookups plus stable count|Cold median ≤30 s, repeat same 20 after 1 s. Graph refresh for one function body p95 ≤500|
|LSP launch through initialize response, then first correct probe definition|Warm medians ≤1 s and ≤5 s respectively. Separate server work from client dispatch p95 ≤5|
|Remote, fixed server and wired link shaped to 50 ms RTT, 100 Mbps, zero loss|Warm definition request to result p95 ≤200, local echo same as local. Separately inject 1% loss and reconnect|
|Extended vs Rust, paired identical edits and startup|Added median warm start ≤100, p95 input delay delta ≤5. Report per-extension CPU and memory|
|Agent replay, 100 tool messages of 1 KiB at 10/s, staged 10-file diff|Broker receive to decision p95 ≤10 excluding human wait, added private memory ≤80 MiB excluding external model. Disabled helpers zero|
|Energy, battery, fixed brightness 150 nits, radios fixed, 30 min loop alternating 60 s typing and 60 s reading|Median Wh ≤1.10× lowest comparable baseline, report absolute Wh and idle-subtracted joules/task. No claim without calibrated meter or adequate battery resolution|

Use hardware-triggered input LED plus ≥240 fps camera for external samples. Measure from switch signal to first changed pixels in a fixed region. State frame resolution and display scan position. For startup inject a harmless sentinel at first content detection, time detection overhead and verify undo restores the known hash. For index probes query m0, m25 … m475, function f99 in each. Use server logs only for an additional diagnostic lane. Record inability to expose comparable signals as unavailable.

## Repetition, statistics and reproducibility

Minimum 30 independent cold launches, 100 warm and other short runs per cell, 10 separate sessions × 1,000 events for steady-state tails, five paired battery runs starting within the same 5% charge band. For sample sizes under 100 report median, range and raw values only. Require ≥1,000 events for p99 and flag within-session correlation. Increase independent repetitions if intervals overlap decision boundaries. Timeout 120 s per interactive operation, record censored failures and counts separately. Any incorrect result or crash fails a gate regardless of timing.

Store CSV rows with run, pair, host, build, profile, fixture hash, cache, workload, event, start_ns, end_ns, bytes, outcome, trace path and unit. Use integer subtraction before converting to milliseconds. One-cell summary example, input a JSON array of valid durations in the declared unit. Median uses middle average. Tails use nearest rank.

```js
const a=JSON.parse(require("node:fs").readFileSync(0,"utf8"))
if(!a.length || !a.every(x=>Number.isFinite(x)&&x>=0)) throw Error("invalid sample")
a.sort((x,y)=>x-y)
const n=a.length,q=p=>a[Math.ceil(n*p)-1]
console.log({n,median:(a[(n-1)>>1]+a[n>>1])/2,p95:n>=100?q(.95):null,p99:n>=1000?q(.99):null})
```

For paired effects bootstrap whole matched sessions 10,000 times with recorded PRNG and seed, report 95% percentile intervals for median paired difference and tail deltas. Predeclare primary tests. Claim an advantage only if correctness matches, practical improvement ≥10% and interval excludes parity on the named profiles. Flag >5% reproducible regressions against last accepted build. Publish manifests, raw samples, failed runs and harness together with results after redaction and authorization. Revisit targets after first baseline, version changes prospectively.
