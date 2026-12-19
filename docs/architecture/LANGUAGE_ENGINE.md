# Language engine

A language profile selects file patterns, grammar and query revisions, root discovery rules, approved server descriptors, projection maps and provider priority. Discover from installed user or managed catalogs without running project code. No repository-selected executable, downloads, automatic environment activation or implicit build. Server trust includes its plugins, toolchain and child processes. Apply [execution controls](../security/TRUST_BOUNDARIES.md).

## Syntax path

Use audited, pinned Tree-sitter grammars for resilient local syntax. For each document keep a worker-owned parse tree and language revision. Stream UTF-8 chunks from the immutable snapshot. Apply [incremental tree edits](https://tree-sitter.github.io/tree-sitter/using-parsers/3-advanced-parsing.html) with old/new points in application order, then parse against that edited tree. Reset after missing revision, grammar change, inconsistent projection or excessive edit volume. Limit query match counts and work time. Refresh highlighting, folding, structural selections and candidate object queries over edited ranges plus changed enclosing scopes. A text change can preserve tree shape, so include actual edits. Report error nodes and partial results.

For embedded code, host owns ordered injection spans and virtual documents with reversible mapping. Reject writes across holes, changed delimiters or mixed host regions without an adapter. Missing grammar falls back to plain text. Reduced mode disables whole-document parse. Test incremental results against fresh parsing.

## Server state machine

Dormant → approved → spawning → initializing → ready → draining → stopped or backoff. Key by host, workspace roots, toolchain/configuration and language. Use supervised stdio JSON-RPC with bounded headers and payloads. Advertise only implemented [LSP 3.17 baseline capabilities](https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/). Intersect client, server, adapter, current dynamic registrations and local policy. Unsupported features are disabled with reason. A remote supervisor maps URIs and forwards typed results over the negotiated remote channel.

- After initialize and initialized, send didOpen from latest unsaved snapshot. Maintain monotonic per-session protocol versions mapped to document revisions. Queue ordered didChange according to negotiated full or incremental sync, always relative to last sent state. Resync on gaps via supported close/open or new session. Send save only after disk acknowledgement and close on retirement. Restart before protocol counter overflow.
- Send requests only after corresponding sync. Record provider epoch, document version, projection, request and cancellation IDs. Cancel superseded work and suppress late replies. Unversioned diagnostics are advisory and clear on changes. Pull reports and semantic-token deltas require a matching previous result ID. Request full data after mismatch. Reinitialize after crash per [restart policy](CONCURRENCY.md).
- Choose one primary mutation provider per language/scope. Aggregate diagnostics, definitions, references, call/type hierarchies and symbols with source labels and deduplication. Never combine competing edits implicitly. Completion, signature help, hover, inlay hints and semantic coloring degrade independently. Resolve additional completion edits, format, rename, code actions and server applyEdit through normal version guards and review. Treat executeCommand as a distinct effect.
- Refuse oversized full sync before allocating. Limit concurrent open documents. Degrade to syntax, search or manual navigation and show unindexed scope. Do not fake reference completeness.

## Rollout targets

Rust first with rust-analyzer and explicit Cargo feature set. Then C/C++ via clangd and compilation database, Python via a selected server and environment, TypeScript/JavaScript via a compatible language-server adapter and project config, Go via gopls and module roots. These are candidate pairings. Pin and test discovery, incremental sync, cold start, restart, generated sources and offline licensing individually. No language switches in core.
