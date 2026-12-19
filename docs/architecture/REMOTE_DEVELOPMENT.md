# Optional remote workspaces

|Local endpoint|Remote worker on host|
|---|---|
|Native input, authoritative draft revisions, undo, review, credentials and local policy|Authoritative saved files, watchers, project indexes, toolchain and remote policy enforcement|
|Local immediate edit echo and optional local syntax|Versioned in-memory overlays for remote LSP, search, test, terminal and debugger|
|Present typed extension data and agent proposals|Only approved remote extensions or agents with host-specific grants and isolated scratch|

Start with Linux over SSH using a maintained client, authenticated host keys and user identity. Reject changed keys until verified, disable implicit forwarding and repository-provided SSH config. No custom encryption. Use an authenticated local pipe for explicitly selected WSL distribution or trusted container runtime, verify worker identity and avoid broad host mounts. Neither guest type alone confines a tool. Managed hosts must meet both policy sets. Local-only mode contains no remote service dependency.

Handshake verifies worker package, protocol major, additive minor features, host and workspace identity, root mapping, policy digest, permissions, quotas and session nonce. Require a recognized policy pairing and enforce the stricter intersection at both ends. Disable effects on mismatch. Length-bounded frames carry session epoch, sequence, request ID, operation, expected revision, deadline and response. Give control and edit sync priority over bulk transfer. Limit in-flight bytes and streams. No direct network exposure of language ports or debug adapters.

Open lazily from a checked remote revision. Batch ordered changes against last acknowledged base. Use fresh snapshot on gaps. Never delay local typing for RTT. Tag server responses with applied version. Save through conditional request with unique attempt ID and expected remote identity. Worker journals outcomes before acknowledgement. A lost reply prompts outcome lookup and fresh disk comparison, never blind replay. No atomic transaction spanning hosts. If provider lacks a required replace primitive, limit to preview or explicit export.

Disconnect marks facts stale, freezes remote writes and revokes leases on expiry. Preserve permitted local drafts only under approved storage policy. If caching is forbidden, require explicit ephemeral-mode consent or decline remote editing. Resume after authentication, policy check, new epoch, acknowledged revision and manifest reconciliation. Three-way merge divergent drafts. Do not replay terminal input, debug launches or agent effects automatically. Remote machine administrators can inspect remote content. Document this before first connection.
