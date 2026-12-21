# AXIOM • Phase 02 architecture

**Design for review, 19 December 2026.** Start with a headless Rust document library. A native desktop host serializes changes, runs trusted computation over immutable snapshots and mediates effects. Editing, navigation, refactoring, projects and debugging use locally provisioned tools. No mandatory network, account, telemetry, agent runtime or enterprise controller. No production implementation is authorized by this document.

[Phase 11](docs/engineering/RENDERING.md) exercises the lower-stack presenter from [ADR 021](docs/adr/021.md) in a separate desktop executable downstream of workspace and core. Toolkit adoption awaits E3.

[ADR 022](docs/adr/022.md) adds a [single-window shell](docs/engineering/NATIVE_UI.md) in the same executable. The event owner maps visible controls to commands and platform effects. The renderer owns no grants. The ordered writer acknowledges the binding of a newly created path.

## Read in workflow order

|Question|Contract|
|---|---|
|Who owns the editor?|[System flow](docs/architecture/SYSTEM_DESIGN.md), [components and professional tooling](docs/architecture/COMPONENT_MODEL.md), [Cargo graph](docs/architecture/DEPENDENCY_GRAPH.md)|
|What constitutes an edit?|[Core](docs/architecture/EDITOR_CORE.md), [storage](docs/architecture/TEXT_MODEL.md), [Unicode](docs/architecture/UNICODE_MODEL.md), [commands](docs/architecture/COMMAND_ENGINE.md)|
|How does it stay interactive?|[Scheduling](docs/architecture/CONCURRENCY.md), [rendering](docs/architecture/RENDERING.md), [performance allocations](docs/architecture/PERFORMANCE_BUDGETS.md)|
|How does a rename become a save?|[Language tools](docs/architecture/LANGUAGE_ENGINE.md), [semantic grammar](docs/architecture/SEMANTIC_ENGINE.md), [transactions](docs/architecture/TRANSACTION_ENGINE.md), [graph](docs/architecture/ARCHITECTURE_INTELLIGENCE.md)|
|What survives a restart?|[Workspace](docs/architecture/WORKSPACE.md), [persistence and logs](docs/architecture/PERSISTENCE.md)|
|Who may act?|[Boundaries](docs/security/TRUST_BOUNDARIES.md), [STRIDE review](docs/security/THREAT_MODEL.md), [enterprise controls](docs/architecture/ENTERPRISE.md)|
|What is optional?|[Agent adapters](docs/architecture/AGENT_RUNTIME.md), [extension hosts](docs/architecture/EXTENSION_RUNTIME.md), [remote placement](docs/architecture/REMOTE_DEVELOPMENT.md)|
|How is this challenged?|[ADRs](docs/adr/README.md), [24 PRD mappings](docs/architecture/REQUIREMENTS_TRACEABILITY.md), [tests and experiments](docs/architecture/TESTING_STRATEGY.md), [roadmap](ROADMAP.md)|

## Consistency review

- **Cost of serialization.** A single writer is viable only if it performs bounded checks and swaps. Large transformations, shaping, server work and persistence leave that path. Use instrumented contention as the trigger for redesign. Avoid a dedicated actor framework, distributed bus and per-subsystem crates.
- **One workflow.** A human, macro or constrained agent proposes a rename. The host maps syntax and semantic evidence to a revision-bound plan. A changed caller invalidates the approval. Publishing updates in-memory readers together. Saving separately checks disk identity and records recovery evidence. Staging in Git remains an independent action. Search, graph and LSP overlays all name the same revisions.
- **Optional means removable.** M8 is scheduled before M9 for capacity only. No extension, security, remote or administration contract requires a model. Agent adapters consume the shared command and transaction interfaces. Signed local artifacts can provision disconnected machines. Privileged optional effects remain unavailable if enforcement cannot be verified.
- **Complexity removed.** No custom text tree, GUI compatibility framework, generic remote RPC server, mandatory async runtime, graph database service or marketplace at M2. Keep static data before executable plugins. A separate crate needs an independent consumer, build or isolation reason.
- **Evidence limits.** Phase 01 comparator evidence motivates workloads. It does not establish speed or product superiority. Candidate crates, OS confinement, accessible layout, filesystem durability and resource envelopes require measured validation. Do not adopt a preferred library, advertise a platform or widen the first release on the strength of this review alone.

[Progress and next gate](PROGRESS.md) records assumptions and unresolved decisions.
