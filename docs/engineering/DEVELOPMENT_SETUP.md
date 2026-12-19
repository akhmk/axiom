# Development setup

## Prerequisites

- Git and rustup. The project pins stable Rust 1.100.1, rustfmt and Clippy in [rust-toolchain.toml](../../rust-toolchain.toml). The Edition 2024 minimum is Rust 1.85.0. Use the pinned toolchain for formatting and linting.
- Windows x64: choose **Desktop development with C++**, x64 MSVC and an available Windows SDK in Visual Studio or Build Tools. Check `rustc -vV` for `x86_64-pc-windows-msvc`; if the linker/SDK is not detected, use the **x64 Native Tools Command Prompt**, then change to the checkout. Do not replace the repository target with GNU merely to bypass missing MSVC.
- Linux x64: native GNU target, C linker/compiler and libc headers (e.g. `build-essential` on Ubuntu).
- macOS arm64: Xcode Command Line Tools and installed SDK (`xcode-select --install` if absent); check the host with `rustc -vV`. Other target triples are not validated by this milestone's CI configuration.

Install rustup from the [official Rust site](https://www.rust-lang.org/tools/install). No global toolchain override is needed. On an already provisioned host, run the commands below from the workspace. Add a caret or backtick only for line continuation in your chosen shell; these are ordinary single-line Cargo invocations.

```text
rustc -vV
cargo --version
cargo fetch --locked
cargo build --workspace --locked --offline
cargo run --locked --offline --bin axiom -- --version
cargo run --locked --offline --bin axiom -- --help
cargo test --workspace --locked --offline
```

Rustup may download the pinned compiler/components **before Cargo starts**. Once provisioned, project builds and tests use no downloads. Cargo's `--offline` does not install a missing compiler. Use [CI strategy](CI_STRATEGY.md) for the full gate and [dependency policy](DEPENDENCY_POLICY.md) for the separate security tool.

## Troubleshooting

- Missing `link.exe` / SDK libraries: install the C++ and SDK components, or start the x64 developer shell. Confirm the Windows target, no path to an unrelated linker, and available disk space.
- Locked resolution error: check the committed lockfile and use the pinned Rust. Do not regenerate it merely to hide an unexpected change.
- Network/proxy error while provisioning: request the approved distribution mirror or organization CA and use the standard rustup/Cargo configuration in the user environment. Never disable TLS verification. Build and test can be rerun offline after provisioning.
- Sync-folder latency or contention: override `CARGO_TARGET_DIR` to a local nonsynced scratch directory for the session. Keep OS save probes and future benchmark data off sync folders. Do not commit machine-specific paths.
