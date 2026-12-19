# AXIOM • Product vision

Decision proposed for review, 19 December 2026. Working name only.

**Make a change to a program, inspect its consequences and retain control of every write.** Start with developers maintaining existing Rust projects. Their recurring job is to trace an unfamiliar API, change its callers, verify behavior and keep unrelated work intact. A small team should be able to reproduce that workflow on a disconnected workstation.

## Product contract

- Native Rust-first desktop on Windows, Linux and macOS. Keyboard commands, pointer controls and assistive technology invoke the same operations. Typing always works while analysis catches up.
- Files remain ordinary files. With a provisioned compiler, language server and debug adapter, editing, navigation, refactoring, project tasks, tests and debugging work with networking denied. No login, subscription, AI model or vendor daemon required.
- Users can work as text editors first. Select a symbol or structural object, see matching uses, narrow scope and preview the result. Every suggestion discloses its evidence, freshness and limits. When a provider fails, keep editing and invalidate its claims.
- Higher-risk changes use one review surface across human commands, macros, extensions and optional agents. Organizations can govern executable tools locally without uploading code.

## Who to serve first

1. Individual maintainers of multi-crate libraries need predictable feedback on modest laptops. Demonstrate value on one real migration with dirty buffers.
2. Professional teams need repeatable reviews across platforms. Earn replacement use by matching daily Git, debug, terminal, search and accessibility workflows.
3. Restricted enterprises need managed distribution and evidence of enforcement. Validate demand with administrators before building a service.

Defer simultaneous collaboration, hosted compute, an extension store, language breadth, binary editing and arbitrary remote mounts. Avoid Electron, a VS Code API compatibility promise and a proprietary project format. A compact Rust workflow is a test of the product thesis, not an upper bound on language support.

## Decision metric

Measure independently correct, validated cross-file tasks per hour, including review and recovery time. Pair with lost edits, unintended writes, assistive task completion, offline success and resource tails. A faster workflow with any silent data loss fails. Compare against the participant's configured incumbent as well as clean profiles. Continue only if [differentiation trials](DIFFERENTIATION.md) justify migration cost and [performance gates](../engineering/PERFORMANCE_STRATEGY.md) hold.
