# CI strategy

`ci.yml` checks pushes to `main` and pull requests targeting `main` or the Phase 05–10 branches. Native Windows x64 MSVC, Linux x64 GNU and macOS arm64 jobs verify the host triple, reviewed direct dependency graph, tests and smoke workloads through runtime contention. Linux also tests the Rust 1.85.0 floor in both feature configurations. A separate Linux job runs instrumented history and workspace tests with AddressSanitizer on nightly-2025-10-01. This development-only toolchain does not enter release builds. Results refer only to the exact revision and runners used. The desktop tests exercise headless geometry with installed system fonts. Native jobs have 30 minutes for the expanded graph.

Linux additionally runs the release [window probe](RENDERING.md) with software Vulkan on Xvfb and headless Weston, bounded to 90 seconds per process. Missing test packages come from the ephemeral runner's configured Ubuntu repositories. No hardware GPU required. Physical display tests remain opt-in.

```text
cargo fetch --locked
cargo fmt --all -- --check
cargo check --workspace --locked --offline
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo test --workspace --locked --offline
cargo test --workspace --doc --locked --offline
cargo check --workspace --no-default-features --locked --offline
cargo check --workspace --all-features --locked --offline
cargo build --workspace --release --locked --offline
cargo +1.85.0 test --workspace --locked --offline
cargo +1.85.0 test --workspace --all-features --locked --offline
cargo run --release --locked --offline -p axiom-bench --features buffer -- cursor smoke
cargo run --release --locked --offline -p axiom-bench --features buffer -- command smoke
cargo run --release --locked --offline -p axiom-bench --features buffer -- history smoke
cargo run --release --locked --offline -p axiom-bench --features buffer -- workspace smoke
cargo run --release --locked --offline -p axiom-bench --features buffer -- runtime smoke
cargo deny --locked check
```

The last command runs in a Linux supply-chain job with a versioned, SHA-256-pinned upstream cargo-deny binary and a fresh advisory fetch. Checks are mandatory, not ignored if an advisory source is unavailable. Do not interpret a pass as a full security audit. Validate changes to Actions with `actionlint` (locally verified tool version 1.7.12 when available).

Phase 04 extends each native lane with a three-launch release smoke, held-process CPU/memory observation, schema validation and inconclusive self-comparison. The independent `performance.yml` runs 100 observational warm launches weekly, on manual dispatch and published releases. Shared runners never gate on timing. Raw results are ephemeral, not uploaded; no dedicated hardware or paid service is provisioned.

No `pull_request_target`, write permissions, workflow secrets, enablement of paid services, artifact signing, or deployment. Checkout actions are full-SHA pinned, with no persisted credentials. Avoid cross-PR cache trust; this small workspace has no caching. Outdated runs for the same branch or PR are canceled. Repository-level branch protection and required checks are controlled by the owner, not this workflow.
