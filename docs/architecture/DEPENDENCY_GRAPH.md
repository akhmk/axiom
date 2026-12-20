# Cargo boundaries and dependency direction

[ADR 019](../adr/019.md) introduces axiom-workspace → axiom-core at M2e. The optional benchmark buffer feature consumes both libraries. OS effects, encryption and native dependencies stay outside core. CLI integration is deferred. Earlier milestones below describe the prior graph.

Phase 05 adds [axiom-core](../../crates/axiom-core/Cargo.toml) for text only. The optional benchmark buffer feature consumes it. Core has no dependency on app or benchmarks. The application still has no dependencies.

Phase 02 defined the dependency boundaries. The approved [Phase 03 exception](../adr/017.md) creates the virtual workspace and its single axiom-app CLI-only package before M2. There is no editor core, platform dependency, or placeholder crate in the dependency-free Phase 03 graph.

Phase 04 adds an independent, no-dependency Rust tool under `benchmarks/` that drives a sibling binary. Neither workspace package imports the other. No application-to-tool edge, frontend runtime or editor component is added.

At M2 add axiom-core as the first editor library. Pure text, versioned documents, selections, command data, plans and history are modules. Keep the single-file save state machine pure. Test OS effects via an integration fixture outside the library. Add the app → core edge only when a real consumer exists. Platform and UI adapters still require their applicable validation gates. No empty crates.

```mermaid
flowchart TD
  App[axiom-app composition root] --> Core[axiom-core]
  App --> Platforms[Platform and render adapters]
  App --> Services[Workspace and tool adapters]
  Platforms --> Core
  Services --> Core
  Core --> Text[Private text backend]
```

Platform and service boxes begin as app modules. Both consume core values. Neither imports the other. The app connects them. Core knows nothing of filesystems, native handles, async executors, databases, plugins, enterprise identity or language providers. Core returns effect descriptions. Only the host can execute them. Within core, command planning depends on document and selection primitives, history stores changes and immutable roots, text depends only on coordinates and the chosen buffer. A public facade owns mutation. External consumers receive opaque IDs, snapshots, checked constructors, changes and structured errors. Keep raw rope, revision constructors and caches private.

Split an adapter only for independent build/test cost, second consumer, OS dependency or runtime boundary. Separate helper binaries consume a narrow versioned wire schema, never a serialized Rust object layout. No reusable traits for hypothetical backends. A terminal frontend needs only the same facade.

## Build policy proposal

- Edition 2024, resolver 3, provisional library MSRV 1.85.0 (edition floor [Rust guide](https://doc.rust-lang.org/edition-guide/rust-2024/index.html)). Validate dependencies on floor and pinned stable before promising support. App may require newer pinned stable, particularly GPUI. Record both in CI, document every increase.
- Centralize compatible ranges, lock resolved workspace dependencies for reproducible builds. Review transitive changes, build scripts, native links, unsafe code, advisories, licenses, sources and binary size before additions. Retain MIT baseline. Require explicit review for copyleft, assets and redistribution. Prefer standard library for small tasks.
- Initially no feature switches in core. Later additive app features for agents, executable extensions, remote and management, absent from minimal build. Compile-time presence grants no runtime rights. Target-specific OS dependencies only in platform modules. Test minimal, default, supported combinations and disabled paths.
- Dev with assertions and overflow checks, test both debug and optimized invariants, release with symbols archived separately. Measure thin LTO before enabling. Preserve worker unwind boundaries when relying on them. No speculative native CPU tuning for distributed builds.
- Forbid unsafe in core. Confine required FFI to audited adapter modules with safety contracts, thread affinity, ownership, validity, teardown and negative tests. Check package graph, forbidden imports, feature leakage and cycles with cargo metadata plus source review at each boundary change.
