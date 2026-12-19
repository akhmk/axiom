# Incremental architecture intelligence

Start with dense in-memory adjacency lists for a bounded active shard and reverse edges. Add a disposable local SQLite cache only for measured cold-start or large-repository needs. Store generation, schema, root, fingerprint and analyzer version with each shard. One writer commits changed shards and a generation manifest. Queries pin an immutable in-memory generation or bounded read transaction. Do not attach a graph database service.

## Schema

- Nodes represent files, modules, packages, symbols, functions, types, tests and declared boundary groups. Logical key combines language, workspace namespace, package identity, target/configuration and provider-stable semantic ID. Fallback qualified name, kind, signature and anchor is provisional. Split ambiguity and reconcile renames only with explicit evidence. Never key solely on byte offsets.
- Edge has source, kind, destination or unresolved token, evidence span, tool/version, configuration, generation, extraction method, confidence and freshness. Kinds include contains, imports, references, calls, defines, implements, derives, depends, exercises and crosses-boundary. Compiler-confirmed, provider-reported, possible and unresolved remain separate. Cross-language joins need a declared contract such as verified FFI binding or generated schema. Name similarity supplies a hint only.

## Updates and queries

1. Mark changed file facts stale synchronously with publication. Derive new syntax and local edges against that snapshot. Replace outgoing edges and reverse postings together. Body-only changes refresh callers when inference or inline behavior can escape. For changed exports, invalidate dependent strongly connected components to a fixed point. For compiler flags, dependency lockfile or generator change invalidate affected targets. Unknown scope triggers conservative shard rebuild.
2. Publish only if all input stamps still match. During recomputation retain a clearly labeled previous snapshot or return pending. Periodically compare incremental output with full fixture rebuild. Staged transactions overlay affected shards for impact review without polluting committed facts.
3. neighbors, reverse_dependencies, related_tests, references and type_relations return paginated evidence. impact walks reverse edges with visited set and depth, work and time limits. cycles uses SCCs over the requested subgraph. boundary_violations supplies shortest supporting paths and policy version. Reports carry coverage, truncation and freshness. Absence of a test edge never means no tests needed.
4. Limit active graph to the [index allocation](PERFORMANCE_BUDGETS.md). Page by package, evict cold shards and bound postings and cursors. On pressure narrow to open roots with explicit coverage. If cache invalid, delete only owned disposable indexes after confirming location, then rebuild. No full reindex per keystroke.
