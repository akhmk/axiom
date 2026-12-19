# Configuration, persistence and observability

|Class|Format and owner|Lifecycle|
|---|---|---|
|Durable preferences|Versioned TOML for user and inert workspace settings, keymaps, language profiles, themes, agent and extension namespaces|Human-readable with field-level validation. Default offline, telemetry off, no auto-execution.|
|Policy and protocols|Signed exact bytes of versioned JSON bundle and separately bounded wire JSON|Strict parsing, reject duplicate or unknown security keys, pin policy schema. Sign the distributed representation, avoid ambiguous reserialization.|
|Session and recovery|Private versioned manifest, draft blobs, history and transaction progress|Retain through verified save or explicit discard. Session window/view state may reset independently.|
|Derived caches|Memory first, optional SQLite for indexes|Schema or tool mismatch invalidates. Never authoritative for text, grants or recovery. No shared WAL over network or sync folders.|
|Secrets|Platform credential vault via opaque references|Separate per principal and provider. No plaintext fallback. Locking vault suspends secret operations.|

TOML suits hand editing and comments. JSON suits generated records and schemas. A database for preferences would impede offline inspection. Avoid executable configuration and implicit imports. Validate size, depth, types, ranges, references, supported major and allowed origin. Preserve unrecognized noncritical user data when round-tripping. Test effective value with source and explanation. [Enterprise rules](ENTERPRISE.md) govern constraints. An invalid user field falls back to last valid value or safe default. Invalid managed policy cannot downgrade to unmanaged mode.

Apply preferences by copy, validate, migrate sequentially with explicit version and backup, stage and replace locally, then swap the immutable configuration. Detect concurrent modification. Failed migration leaves original readable. Refuse newer durable formats for writes. Never run extension migration code on startup without authority. Session restore stores explicit root IDs, pane state and draft references. Avoid automatic reconnection or execution.

Recovery content is as sensitive as source. Use private local storage outside project trees and sync paths. Require restrictive ACLs and approved protection at rest, with platform vault-backed keys where required. If unavailable, disclose checkpoint limitations before editing, block managed writes requiring protected recovery, offer explicit safe export. Target dirty draft checkpoints within 5 s of first uncheckpointed change under normal I/O. Coalesce without postponing indefinitely. Keep interrupted transactions until resolved. Completed undo bodies expire by declared retention or space cap only after acknowledgement. Retain decision metadata separately. Crash-safe history is bounded, never a substitute for version control.

## Diagnostics

Local default warn/error. Opt-in info/debug expires after session. Allowlist stable error codes, coarse timings, queue counts, component version and short-lived random correlation IDs. No source, paths, command lines, prompts, credentials, raw server output or stable machine identifiers. Bound ordinary logs to three 2 MiB segments and seven days, whichever comes first, as an initial support limit. Enterprise audit retention is separate. Scrub before writing. Disable automatic crash uploads and memory dumps in the product. Offer reviewed local export only. OS crash handling is outside the editor guarantee. No mandatory telemetry.
