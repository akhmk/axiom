# AXIOM

AXIOM is an early-stage native, local-first development environment. The [headless Rust text buffer](docs/engineering/TEXT_BUFFER.md) supports [logical navigation and multi-cursor editing](docs/engineering/CURSOR_ENGINE.md) through a [typed command engine](docs/engineering/COMMANDS.md) with [branching undo and optional protected history](docs/engineering/HISTORY.md). The independent CLI checks packaging and command behavior. It does not open files or present an editor.

The [local workspace](docs/engineering/WORKSPACE.md) and [bounded runtime](docs/engineering/RUNTIME.md) support background file operations, checked command results and protected session checkpoints in a trusted headless host.

The [native desktop harness](docs/engineering/RENDERING.md) opens a single explicit file. Use `cargo run --locked --release -p axiom-desktop -- --probe` for a disposable round trip, or replace `--probe` with a trusted local file path. Saving replaces that file under the [basic metadata policy](docs/engineering/WORKSPACE.md). Use copies for evaluation. No automatic recovery in this harness.

## Build and run

The [Phase 09 host library](docs/engineering/WORKSPACE.md) adds guarded local saves, multi-root discovery, external change reconciliation and optional encrypted draft and session recovery. No automatic persistence or CLI file operations are enabled.

Install the native prerequisites in [development setup](docs/engineering/DEVELOPMENT_SETUP.md). With rustup available, this checkout selects the pinned toolchain.

```text
cargo fetch --locked
cargo build --workspace --locked --offline
cargo run --locked --offline --bin axiom -- --help
cargo run --locked --offline --bin axiom -- --version
cargo test --workspace --locked --offline
```

For conventions and checks see [contributing](CONTRIBUTING.md). For the reviewed design and remaining experiments see [architecture](ARCHITECTURE.md), [roadmap](ROADMAP.md) and [progress](PROGRESS.md). See [security reporting](SECURITY.md) for sensitive issues.

|Path|Purpose|
|---|---|
|`crates/axiom-app/`|Native executable, small CLI library and tests|
|`crates/axiom-core/`|Versioned text, per-view selections, editing plans and differential tests|
|`benchmarks/`|Independent Rust [benchmark runner and synthetic fixture generator](docs/engineering/BENCHMARKING.md)|
|`docs/architecture/`, `docs/adr/`|Architecture and decision records, including unvalidated proposals|
|`docs/engineering/`|Development, CI, dependency, quality and performance practices|
|`experiments/`|Standalone design probes, not production code|
|`.github/workflows/`|Cross-platform validation and dependency policy|

The existing [MIT license](LICENSE) is unchanged. AXIOM is a working name; no trademark clearance is claimed.
