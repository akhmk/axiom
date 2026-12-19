# Semantic editing

Offer one grammar through mode, palette and pointer inspector. The canonical order is object → relation* → scope → filters* → action → review. An action-first shortcut collects missing fields and compiles to the same normalized program. No stage accesses model inference implicitly.

|Stage|Contract and examples|
|---|---|
|Object|A syntax node, expression, loop, branch, function, method, class, type, module, package, symbol, reference or dependency. Carry snapshot span, kind, descriptor and optional resolved symbol.|
|Relation|Parent/child, declaration, usages, type, caller, callee, importer, dependency. Map a set to a set with stable ordering by root, file and range. Reject unsupported relations.|
|Scope and modifiers|Current selection, module, package, root or workspace, then visibility, test-only, generated, exact-only, depth and cardinality. Show excluded and unresolved counts.|
|Action|Select, navigate, duplicate, replace, extract, rename, move symbol or update imports and dependent calls. Each declares acceptable evidence, expected inputs and validation recipe.|
|Review|Present one plan plus coverage, evidence paths, group dependencies, unresolved scope, expected checks and side effects.|

### Evidence contract

- Syntax supports structure and literal rewrites. A matched node or clean parse does not establish behavior preservation.
- LSP offers provider-specific edits and identities within an advertised scope. Preserve annotations, URI versions and limitations. Use prepare-rename when available.
- Compiler-backed rules may assert binding or type facts only for the exact target, flags, source generation and compiler that produced them. Require a language adapter for extraction, visibility, import rewrites and movement. Validate captures and affected call sites.
- Static analysis may provide possible edges, rule warnings or test suggestions. Approximate edges cannot authorize broad rewrites.
- Generated suggestions enter as untrusted candidate text. Recompute all evidence locally. The grammar and deterministic adapters operate with agents removed.

### Rename trace

Select function at caret → resolved uses → current workspace → exclude generated → rename to parse_item. Preserve originating declaration identity through traversal. Ask primary provider for a declaration-aware plan. Check returned target set against resolved bindings and display required edits outside requested scope. If an excluded use is required, stop or expand scope with consent. Never drop necessary edits to satisfy a filter. Stable-sort and fingerprint all touched and read inputs. Preview same-name exclusions. Run syntax and approved compiler/test checks on the isolated candidate. A changed caller during review invalidates approval. Re-resolve from a fresh generation.

A macro stores grammar version, selectors, parameters, minimum evidence and expected counts. Rebind every execution. Determinism covers normalization of identical inputs and captured provider outputs, not a guarantee of identical third-party responses. Compare plan fingerprints before publication. Rollback is a guarded inverse in the [transaction engine](TRANSACTION_ENGINE.md).
