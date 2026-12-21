# Phase 05 diagnostics

These synthetic probes run outside the workspace. See [results and E1 instructions](../../docs/engineering/TEXT_BUFFER.md). Use separate disposable Rust 2024 binaries with Rust 1.100.1, a private target directory and `panic = "abort"` in the release profile. Give each a path dependency on the checked-out `crates/axiom-core`. Copy the workspace lockfile as a starting point, run `cargo fetch` in scratch, review the additional crates and retain the resulting lockfile locally. Use locked offline builds thereafter. Keep logs, failures and corpora private.

## Allocation counts

Use [allocations.rs](allocations.rs) as `src/main.rs` with `stats_alloc = "=0.1.10"` from crates.io (MIT, no transitives). Run `cargo run --release --locked --offline` once per revision. The diagnostic wraps the system allocator in this binary only. It uses atomic counters and delegates allocation through the crate's unsafe GlobalAlloc implementation. No workspace allocator or dependency changes. Do not time this binary.

Each region excludes setup and printing and keeps the result alive through the counter read. Counts cover the whole single-threaded process during the operation. Allocated bytes include positive realloc growth, freed bytes include shrinkage and objects from earlier regions. They do not give peak live bytes, allocation sites or allocator overhead. Compare the same target and build settings.

## Coverage-guided differential replay on Windows x64

Use [fuzz.rs](fuzz.rs) as `src/main.rs` and copy [differential.rs](../../crates/axiom-core/tests/differential.rs) beside it. Add the same Ropey, unicode-segmentation and proptest dependencies and feature flags as [core](../../crates/axiom-core/Cargo.toml), all as normal scratch dependencies. Add crates.io `libfuzzer-sys = "=0.4.13"` (MIT or Apache-2.0, plus NCSA). Its build script and native FFI stay isolated. The tested build used the installed MSVC 14.51.36231 x64 runtime, not a downloaded compiler or a nightly toolchain.

In a disposable PowerShell session with the x64 developer environment set, use the following from the scratch package. The native thunk supplies coverage section symbols. This does **not** enable AddressSanitizer. Check for nonzero loaded counters and increasing coverage. The runtime warned about missing sanitizer crash, stack and death callbacks. Save and inspect any failures before rerunning.

```powershell
$env:CUSTOM_LIBFUZZER_PATH = Join-Path $env:VCToolsInstallDir 'lib/x64/clang_rt.fuzzer_MD-x86_64.lib'
$env:CUSTOM_LIBFUZZER_STD_CXX = 'none'
$env:RUSTFLAGS = '-C passes=sancov-module -C llvm-args=-sanitizer-coverage-level=3 -C llvm-args=-sanitizer-coverage-inline-8bit-counters -C llvm-args=-sanitizer-coverage-pc-table -C llvm-args=-sanitizer-coverage-trace-compares'
cargo rustc --target x86_64-pc-windows-msvc --release --offline --locked -- -C link-arg=/SUBSYSTEM:CONSOLE -C link-arg=/INCLUDE:main -C link-arg=clang_rt.asan_dynamic_runtime_thunk-x86_64.lib
```

Use a fresh empty `corpus` directory. Run the resulting executable with
`corpus -seed=5005 -max_len=600 -max_total_time=60 -runs=500000 -rss_limit_mb=512 -timeout=5 -print_final_stats=1`.
Every input checks strict byte and stream admission, then uses six bytes per operation, zero-padding the final partial operation. Up to 100 operations share the flat oracle. Replay an artifact by passing its path instead of the corpus. Time-limited campaigns vary even with the same seed. Run the independent shrinking properties and Unicode conformance suite separately.
