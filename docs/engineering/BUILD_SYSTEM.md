# Build system and measurement

The virtual workspace uses resolver 3 and central package metadata. The CLI remains independent under [ADR 017](../adr/017.md). The workspace adapter and optional benchmark workloads consume the headless core. The benchmark-only build script captures sanitized provenance.

```text
cargo fetch --locked
cargo metadata --format-version 1 --locked --offline
cargo tree --workspace --locked --offline --edges normal,build,dev
```

Direct graph summary (including optional and development edges)

```text
axiom-app v0.1.0
axiom-bench v0.1.0 -> axiom-core, axiom-workspace (buffer feature)
axiom-workspace v0.1.0 -> axiom-core, fs2, sha2, chacha20poly1305, getrandom, zeroize, platform libc or winapi-util (dev only: proptest)
axiom-core v0.1.0 -> ropey, unicode-segmentation (dev only: proptest)
```

The CI verifies this boundary against metadata; Cargo itself rejects package cycles. The default CLI has no resource probe. The explicit `bench-probe` feature permits a held-process sample; CI verifies both surfaces. When an actual optional component is approved, add edge and feature assertions together with the dependency.

## Profiles

|Profile|Use and rationale|
|---|---|
|dev|Cargo defaults: incremental, unoptimized, debug information and checks for fast iteration.|
|test|Cargo defaults: debug-oriented checks and incremental feedback. Run optimized scenarios separately when they matter.|
|release|Cargo defaults: optimized (level 3), no incremental and no fat LTO opt-in; retains unwind semantics and portable targets. No blanket stripping, CPU-specific tuning or speculative codegen-unit override.|
|profiling|Inherits release and sets `debug = "line-tables-only"` for source attribution without full-variable debug information. Not a shipping profile.|

Build profiling artifacts with `cargo build --workspace --profile profiling --locked --offline`. If release packaging is added, archive required debug symbols separately and verify crash symbolication. Changes to LTO, unwind behavior, optimization or binary size require measurements and must preserve the architecture's recovery model.

## Phase 04 measurements

See the [implemented process harness and fixture guide](BENCHMARKING.md). Add future Cargo benchmark targets under the relevant crate's `benches/` once it owns the operation. Shared synthetic fixtures may go under `benchmarks/fixtures/`; runner helpers and metadata belong under `benchmarks/`. Do not commit generated observations under `benchmark-results/`; preserve approved scrubbed baselines deliberately under `docs/engineering/` with their reproducible inputs and revision. Follow the [performance protocol](PERFORMANCE_STRATEGY.md) and [budgets](../architecture/PERFORMANCE_BUDGETS.md). Record profile, target, OS and hardware, storage and power state, fixture/seed, sample size and warm/cold conditions. Only actual staged workloads are measured; no competitive speed claim.

## Distribution integration points

Lockfiles and immutable toolchain versions are inputs, not claims of bit-identical reproducibility across runners. Test reproducibility under controlled inputs before advertising it. An organization can preprovision tools, vendor reviewed dependencies, use approved private mirrors/CA chains without altering shared manifests, and use `--frozen` after preparing caches. Future releases need separate signing, SBOM, provenance and rollback gates; don't expose signing credentials to PR jobs or imply an unsigned developer artifact is a supported release.
