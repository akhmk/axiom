# Feature comparison • evidence snapshot 2026-12-19

**N** verified native (built in or bundled, including a client for an installed local server). **E** verified add-on. **P** partial, including subset, platform, configuration or preview. **S** external service or separately managed service tier required for the cited path. **X** explicitly unsupported in scope. **?** insufficient evidence. No negative by silence. One demonstrated route suffices. Scores cannot be summed. Consult [sources](SOURCES.md) using each column's evidence bundle. No hands-on validation.

|Key|Compared surface and limits|Evidence IDs|
|---|---|---|
|VC|VS Code including built-in TypeScript, managed settings and optional agent UI|V v3–v5 m13–18 m35 d13 d18–20 k5 k8 k15 B B2 y5 y9 y17 a2 r22|
|VS|Visual Studio Enterprise Windows, selected workloads|VS x24 s1 s2 k17 u15 y16 a5|
|Vi|Vim, build options vary|x6 i2 m32–34 x19|
|Nv|Neovim, LSP capability dependent|x5 x18 n1 n2 u19 m37 a4|
|Ze|Zed, includes installed servers and Business where S|x8 u3 k2–4 m8 m9 m11 m12 z2 z3 y6 y20.1 d30 x25 b9.1 k12 a14 u14|
|Hx|Helix, matching language server and grammar|T25 x7 d15 k19|
|La|Lapce, documented project features|m1 u4 L|
|Cu|Cursor, service and Enterprise where marked|C2 x13 x26 u7 c1.2 b7 k18|
|De|Devin Desktop, excludes legacy Cascade-only evidence|W2 d9 k11 u6|
|IJ|IDEA JVM projects, IDE Services where S|J2 j1 j2 d11 d12 d17 d25 m19–22 m24 m25 m36 k14 a15 u8 D b5 b6 u16 k10|
|ST|Sublime Text 4|x11 x14 x30 d16 m27–29 m40|
|Em|GNU Emacs with optional packages identified|m2–7 m38 m39 u1 u2 u20|
|Qt|Qt Creator with appropriate kit|Q x12 q1 k7.1 y2|
|Co|Codex CLI agent only|A T27 k1|
|GH|GitHub Enterprise Cloud with organizational Copilot service|G G2 b2–4 k9 k20.1 y10|

Fleet excluded from current scoring [F]. GH and Co have no standalone editor comparison here. Their ? cells include out-of-scope functions. VC enterprise management runs against VC, and GH entitlements do not transfer automatically. See [plan distinctions](ENTERPRISE_ANALYSIS.md). Modal means an editing mode grammar. Structural includes syntactic objects. Semantic requires a symbol operation. Transactions require grouped review and recovery, so multi-file edits alone earn at most P. Persistent history includes recoverable local revisions. Large files require an explicit handling path, not an inferred speed. Isolation can be partial crash containment. Verification includes human diff review at P. Governance is scoped to documented admin decisions.

## Editing

|Feature|VC|VS|Vi|Nv|Ze|Hx|La|Cu|De|IJ|ST|Em|Qt|Co|GH|
|---|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|
|Multi-cursor|N|?|?|?|N|N|?|?|?|N|N|?|?|?|?|
|Modal|E|?|N|N|N|N|N|?|?|E|?|E|?|?|?|
|Structural|P|?|N|N|P|N|?|?|?|P|?|P|?|?|?|
|Semantic|N|P|?|P|P|P|P|?|?|N|E|P|?|?|?|
|Undo and redo|N|?|N|N|?|N|?|?|?|N|N|?|?|?|?|
|Persistent history|?|?|N|N|?|?|?|?|?|N|?|?|?|?|?|
|Multi-file transactions|P|?|?|?|P|?|?|?|?|P|?|?|?|?|?|
|Large-file handling|P|?|?|?|?|?|?|?|?|?|P|?|?|?|?|
|Unicode|P|?|N|?|?|P|?|?|?|?|N|?|?|?|?|
|International input methods|?|?|P|?|P|?|?|?|?|?|P|?|?|?|?|
|Accessibility|N|P|?|?|?|?|?|?|?|N|?|?|?|?|?|

## Language intelligence

|Feature|VC|VS|Vi|Nv|Ze|Hx|La|Cu|De|IJ|ST|Em|Qt|Co|GH|
|---|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|
|Completion|N|?|?|P|P|P|P|?|?|N|E|P|?|?|?|
|Symbol navigation|N|?|N|N|N|P|?|?|?|N|N|N|P|?|?|
|References|N|?|?|P|P|P|?|?|?|N|E|P|?|?|?|
|Refactoring|N|?|?|P|P|P|P|?|?|N|E|P|?|?|?|
|Diagnostics|N|N|?|P|P|P|P|?|?|N|E|P|P|?|?|
|Static analysis|P|P|?|?|?|?|?|?|?|P|?|?|P|?|?|
|Type information|N|?|?|P|P|P|?|?|?|P|?|P|?|?|?|
|Dependency graph|?|P|?|?|?|?|?|?|?|N|?|?|?|?|?|
|Call graph|?|?|?|?|?|?|?|?|?|P|?|?|?|?|?|
|Incremental indexing|?|?|?|?|?|?|?|?|?|P|P|?|?|?|?|

## Developer infrastructure

|Feature|VC|VS|Vi|Nv|Ze|Hx|La|Cu|De|IJ|ST|Em|Qt|Co|GH|
|---|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|
|Git|N|?|?|?|N|?|?|?|?|N|?|N|N|?|?|
|Debugging|N|N|?|E|N|P|?|?|?|N|?|N|N|?|?|
|Testing|P|N|?|?|P|?|?|?|?|N|?|?|?|?|?|
|Build systems|N|?|P|P|P|?|?|?|?|N|N|?|N|?|?|
|Integrated terminal|N|?|N|N|N|?|N|?|N|N|?|N|?|?|?|
|SSH|E|?|?|?|N|?|?|?|N|P|?|N|?|?|?|
|WSL|E|?|?|?|?|?|?|?|?|?|?|?|?|?|?|
|Containers|E|?|?|?|?|?|?|?|N|?|?|?|?|?|?|
|Remote development|E|?|?|?|N|?|N|?|N|N|?|P|?|?|?|
|Multi-root|N|?|?|?|?|?|?|?|?|?|?|?|?|?|?|

## Extensibility

|Feature|VC|VS|Vi|Nv|Ze|Hx|La|Cu|De|IJ|ST|Em|Qt|Co|GH|
|---|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|
|Plugin APIs|N|N|N|N|N|?|N|?|?|N|N|N|N|?|?|
|Extension ecosystem|N|N|?|N|N|?|P|?|P|N|N|N|?|?|?|
|Extension isolation|P|?|?|?|P|?|P|?|?|?|P|?|?|?|?|
|Backward compatibility|P|?|?|?|?|?|?|?|?|?|P|?|?|?|?|
|Custom languages|E|?|?|?|E|P|?|?|?|P|E|P|?|?|?|
|Custom commands|E|?|N|N|?|?|?|?|?|?|E|N|?|?|?|
|Themes|N|?|N|N|N|N|?|?|N|?|N|?|?|?|?|

## AI integration

|Feature|VC|VS|Vi|Nv|Ze|Hx|La|Cu|De|IJ|ST|Em|Qt|Co|GH|
|---|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|
|External agents|P|?|?|?|N|?|?|?|N|?|?|?|?|?|S|
|Local models|P|?|?|?|N|?|?|?|?|?|?|?|?|?|?|
|Provider independence|P|?|?|?|P|?|?|?|P|?|?|?|?|?|?|
|ACP|?|?|?|?|N|?|?|?|N|?|?|?|?|?|?|
|MCP|N|?|?|?|N|?|?|P|N|?|?|?|?|?|S|
|Agent permissions|N|?|?|?|N|?|?|P|N|?|?|?|?|N|S|
|Parallel agents|N|?|?|?|N|?|?|S|?|?|?|?|?|?|?|
|Agent isolation|P|?|?|?|P|?|?|P|?|?|?|?|?|P|?|
|Context management|N|?|?|?|N|?|?|P|P|?|?|?|?|?|S|
|Change verification|P|?|?|?|P|?|?|?|?|?|?|?|?|?|?|
|Cost transparency|?|?|?|?|P|?|?|P|?|?|?|?|?|?|S|

## Enterprise

|Feature|VC|VS|Vi|Nv|Ze|Hx|La|Cu|De|IJ|ST|Em|Qt|Co|GH|
|---|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|:--:|
|Identity management|?|?|?|?|?|?|?|S|?|S|?|?|?|?|S|
|Centralized policies|N|?|?|?|S|?|?|S|?|S|?|?|?|?|S|
|Auditability|?|?|?|?|?|?|?|?|?|S|?|?|?|?|S|
|Private registries|N|N|?|?|?|?|?|?|?|S|?|?|?|?|?|
|Offline deployment|P|N|?|?|?|?|?|?|?|S|?|?|?|?|?|
|Governance|N|?|?|?|S|?|?|S|?|S|?|?|?|?|S|
|Administrative controls|N|N|?|?|S|?|?|S|?|S|?|?|?|?|S|
|Security architecture|P|P|?|?|P|?|?|P|?|P|?|?|?|P|S|
|On-premises management offering|?|?|?|?|?|?|?|X|?|S|?|?|?|?|?|

The Cursor X refers solely to vendor-hosted enterprise service deployment [b7]. VS Code P for offline deployment covers preinstallation and managed extensions, not offline completion of the whole ecosystem. IDE Services offline mode requires separate infrastructure. For the next audit capture build, OS, sample project, entitlement, feature command, outcome and exact evidence per cell. Prioritize uncertain accessibility, IME, large files, rollback and agent permissions before any selection decision.
