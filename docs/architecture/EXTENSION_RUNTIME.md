# Extensions

M9 begins with bounded declarative contributions. Prefer data for themes, language descriptions and menu/palette entries. For executable contributions, prototype [Wasmtime](https://docs.wasmtime.dev/security.html) components in a supervised restricted worker per active principal. Compare [Phase 01 evaluation](../research/TECHNOLOGY_EVALUATION.md). Wasm limits guest memory access, but a host import can grant full external authority. A separate worker contains crashes and permits termination. Neither eliminates runtime or kernel risk.

|Alternative|Decision trigger|
|---|---|
|Declarative only|Default when static schema can express the feature. No guest execution.|
|Wasmtime plus versioned WIT|Preferred experiment for portable logic if startup, JIT policy, quotas and SDK stability pass.|
|Native subprocess with restricted IPC|Use for existing LSP, DAP, formatters or agent tools needing native environments, subject to OS controls.|
|In-process native plugin or Node compatibility host|Reject general native ABI and broad ambient authority. Revisit isolated compatibility only with measured demand and distribution rights.|

## Package and API contract

Manifest declares publisher/package identity bound to signing key, semantic version, content digest, license, supported host API range, platform, runtime, exact resolved dependencies, activation events, contribution schemas, requested capabilities and optional quotas. Separate package signature from grants. Immutable dependency closure, no install scripts, no undeclared downloads. Detect cycles, conflicting versions and revoked transitive packages. Package inputs cannot install bundled native code by declaring a theme.

Register host API major and capability set at activation. Support additive minor evolution and two tested compatible revisions. Unknown required operations reject activation. Version WIT worlds independently of internal Rust types. Provide opaque expiring handles for snapshots, bounded span reads, diagnostics, registration, settings, cancellation, scoped storage and proposed edits. No direct buffer mutation, raw pointers or synchronous UI callbacks. Reject stale handles and recheck policy on use.

- Commands, formatters, linters and semantic transforms return typed output, provenance and reviewable changes. Custom UI supplies constrained accessible data and actions. No arbitrary embedded browser or spoofable permission dialogs.
- Language, debugger and agent adapters may register protocol descriptors. Separate consent and confinement for each grammar with native code, executable, workspace integration or remote tool. A plugin cannot delegate grants it lacks.
- Start with no WASI preopens, inherited environment, sockets or subprocess access. Explicit host imports only. Limit linear memory, table growth, fuel, epoch deadlines, host-call duration, payload size, concurrency and stored data. Host enforces blocked-import timeouts outside guest fuel. End worker on repeated faults, revoke handles, preserve user state.
- Discover from local or approved private catalog. Verify signed metadata, compatibility, publisher and content before staging. Activate lazily. Upgrades require consent for new rights. Switch package sets transactionally, retain last approved compatible version unless revoked. On revocation disable active instance, cancel tasks, invalidate leases and audit. Offline revocation cannot precede receipt of a newer trusted bundle.

VS Code interoperability starts with legally reusable metadata, themes, snippets or protocol tools after review and explicit conversion. No marketplace scraping, proprietary redistribution, automatic JavaScript execution or API parity promise.
