# Competitive field • 2026-12-19

Identifiers refer to [source records](SOURCES.md). Versions are the newest stable evidence observed in the indicated feeds, subject to crawl lag, channel and region. No local competitor tests. A repository branch, a shipped build and current online help can differ. Treat the final column as engineering judgment.

## Lifecycle and scope

|Surface|Observed availability and maintenance|Comparator role|
|---|---|---|
|Visual Studio Code|1.151 stable Dec 15 [V]. Active Microsoft distribution, distinguish Code OSS [x17]. Enterprise policies are management features [B B2], no separate editor build established.|Baseline clean, then managed|
|GitHub Enterprise and Copilot|Cloud identity and Server distribution [b2 b10]. Business and Enterprise remain documented Copilot service plans [G2 G], with changing billing. No single desktop version.|Separate entitlement, host integration and inference|
|Visual Studio Enterprise|Windows edition [x24], active VS 2026 family 18.13.2 Dec 16 [VS].|Deep debugger and deployment baseline|
|Vim|9.2.1534 patch observed Dec 17 [VI], active upstream, downstream packages may lag.|Command composition|
|Neovim|0.13.0 Dec 9 [d2 N], 0.14 dev excluded.|Programmable terminal and RPC|
|Zed|1.33.0 stable Dec 16 [Z], active.|Closest native product collision|
|Helix|25.07.1 Jul 18 2025 [d1 H], Nov 2026 commits [y3]. Release lag despite development.|Selection grammar|
|Lapce|0.4.6 Jan 21 assets [L], Nov commits [y4]. Cached latest redirect [d3] showed older 0.4.3. Pin explicit 0.4.6 for comparison pending artifact check.|Second Rust desktop control|
|Cursor|Download page 3.35 [x13], Dec 7 cloud change [C2]. Active editor and distinct agent surfaces, verify installed build independently.|Agent review and migration|
|Windsurf|Current stable log branded Devin Desktop (Windsurf) 3.17.21 Dec 15 [W2 d9]. Cascade retirement notice and JetBrains plugin maintenance [w1 u18] have narrower scope.|Agent workflow transition|
|JetBrains|IntelliJ IDEA 2026.3 [J2] represents active platform. IDE Services [D] is separate. Edition, plugin and language coverage vary.|Semantic depth|
|Fleet|Distribution ended Dec 22 2025, no further updates, vendor points to Air [F]. No current supported version assumed.|Historical design only|
|Sublime Text|4 build 4215 Sep 25 [x14], available with maintenance releases.|Focused GUI control|
|GNU Emacs|31.1 Aug 24 signed archive listed [T28], ongoing source [m2].|Extensibility and longevity|
|Qt Creator|21 Nov 23 release [y2] supersedes indexed 20.0.2 docs [Q].|Native toolchain IDE|
|Codex CLI|0.179.0 Dec 17 [d4 T27 A], active standalone terminal agent.|External process comparator|

## Architecture evidence map

Read each row across both tables. **Unlisted details are unknown**, including precise allocators, GPU usage by view, thread counts, process privileges, IPC encodings, watcher backends, index persistence and update verification unless specifically supported. Native here describes presentation, not isolation. Terminal hosts determine final rasterization and much input behavior. Ownership, managed heaps and process boundaries suggest different experiments, never measured rankings.

|Product|Runtime, display, events and text state|Analysis, files and search|Design consequence to test|
|---|---|---|---|
|VS Code [v1 v2 v3 x17 u9 k5 k6]|TypeScript, Electron workbench, Monaco, separate main/shared and extension processes. 2018 piece tree replaced line array, JS heap.|Historical ripgrep text search, language-specific providers, remote workspace host. URI provider abstraction and optional terminal WebGL.|Line metadata and boundary calls can dominate buffer cost. Measure end-to-end across hosts.|
|Visual Studio [s1 u15 x24]|Managed .NET/WPF view, MEF parts, buffer snapshots and projections. Mixed product language split unknown.|Roslyn syntax and semantic models for C#; no generalization to C++. Project workloads.|Projections enable embedded languages but require explicit coordinate maps.|
|Vim [x19 i1 x6 m32]|C core, terminal or GUI, memline line/block storage. Input combines counts, operators and motions.|Tags, patterns, file buffers and syntax rules. No universal compiler graph established.|Cheap command reuse, substantial learning curve.|
|Neovim [x18 d10 n1 n2 u19]|C and Lua, memline lineage, libuv loop, terminal or attached UI via Msgpack-RPC.|Tree-sitter incremental syntax, LSP clients and editor search, server owns language-specific state.|UI separation permits alternative clients. Synchronous callbacks can still delay input.|
|Zed [T17 z1 T2 u3 m8]|Rust GPUI GPU desktop. Rope over summarized tree supports multiple coordinate metrics. Multibuffers compose excerpts.|Tree-sitter and language server path, project navigation. Index algorithms unresolved.|Benchmark snapshot retention and mapping across excerpts, especially with wrapping.|
|Helix [T25 d15 x7]|Rust TUI, Ropey on inspected branch, multiple selections then action.|Tree-sitter objects, LSP, file picker and workspace search.|Portable structural commands, terminal key collisions documented.|
|Lapce [l1 u4 m1]|Rust Floem, wgpu, Xi rope influences. Proxy component in repo.|Tree-sitter and LSP, remote support. Exact proxy wire and index storage unknown.|Check GPU fallback and proxy lifecycle separately.|
|Cursor [u7 x26 C2]|Vendor documented VS Code fork and shadow workspace experiment. Current split across editor and agent window unknown.|Shadow models enabled testing edits against language services. Cloud processing and indexing governed separately.|Speculative work can duplicate state. Check dirty buffers and memory under concurrency.|
|Devin Desktop [W2 u6 d9]|Changelog describes embedded VS Code instances and web agent UI. No inherited buffer or renderer assumption.|Remote folder and container support. Cascade search evidence is legacy [w1].|Lazy sessions reduce work candidates but complicate readiness metrics.|
|IntelliJ [j1 m24 j2 d11]|JVM platform, Kotlin/Java APIs, UI event dispatch thread and background read/write coordination.|Virtual file system, PSI, project analysis, usages and hierarchies. Remote backend.|Rich shared model demands invalidation, indexing modes and short writes.|
|Fleet [f1]|Historical frontend, workspace local or separate process, Smart Mode backend.|Workspace state separable from intelligence.|Demand loading worth testing. End of distribution supplies no causal performance evidence.|
|Sublime [x30 d16 m27]|Desktop GPU option, separate Python plugin host. Core implementation and buffer unverified.|Symbol indexing and project search.|Host crash containment differs from permissions. Test reload and recovery.|
|Emacs [m2 d5 u1 u20 m3]|C and Emacs Lisp, gap buffer, terminal/GUI commands.|Tree-sitter modes and Eglot LSP, xref and TRAMP [m7 m5].|Test distant edits that move the gap and Lisp work on interactive path.|
|Qt Creator [x12 Q q1]|C++/Qt desktop with plugins.|Clang code model, project kits, native debugger integrations.|Toolchain configuration is part of time to first useful diagnosis.|
|Codex [A d4 k1]|Terminal agent, Rust repository, separate tool processes. No editor buffer role.|Workspace tool context. Persistent index internals unknown.|Measure supervision and review cost separately from model time.|

## Execution and delivery boundaries

|Surface|Customization, process and trust|Debug, shell, remote, AI and delivery|
|---|---|---|
|VS Code [v3 v4 v5 y9 V B2]|Settings/profiles, local Node, web worker or remote host. Restricted Mode limits automatic execution. Extension host privileges still matter.|Adapters, integrated terminal, SSH/WSL/containers via extensions, model and agent controls. Stable updates and managed policies.|
|GitHub [G2 b3 b4 y10]|Organization and enterprise settings apply to service access. Client process and transport vary.|Hosted plans add credits, controls and eligible inference, not a rendering engine. Server deployment does not establish local Copilot inference.|
|Visual Studio [s1 s2 y16 x24]|MEF and galleries, workload installer, layout and admin updates.|Windows debugger and testing, Copilot integration subject to plan.|
|Vim / Neovim [x6 i2 m33 a4 x18 n1 n2 m37]|Vimscript options, Neovim Lua and RPC plugins. Treat in-process scripts as trusted code.|Terminal buffers, Neovim DAP plugin. Platform archives/packages, SSH shell usage distinct from remote backend.|
|Zed [z2 z3 y6 x8 d30 Z]|Settings, Rust-to-Wasm extensions can integrate external servers. Inspect each spawned tool separately.|DAP, terminal, SSH, ACP, model providers, stable releases for desktop platforms. Agent-native permissions can differ from forwarded requests.|
|Helix / Lapce [x7 T25 u4 m1]|Helix keymaps and language config. Lapce WASI plugins. Release archives.|Helix experimental debugging. Lapce integrated terminal and remote workflows. Validate OS-specific packaging.|
|Cursor / Devin [x26 c1.2 d9 W2 C2]|Cursor documents local agent sandbox and backend connections. Devin imports settings with extension compatibility restrictions.|Cloud agents vs local tools, Devin SSH and dev containers. Desktop downloads for Windows, Linux and Mac. Agent permissions cannot be inferred from fork origin.|
|IntelliJ / Fleet [j1 u8 d11 m21 D f1]|Platform plugins interact with shared models, managed profiles possible. Fleet workspace separation historical.|IDEA debugger, terminal, remote backend and managed delivery. No transfer of guarantees to Air.|
|Sublime / Emacs [d16 x11 x14 T28 m4 m5 u2]|Python host vs in-process Lisp. Settings and packages differ in failure radius.|Sublime builds, Emacs GUD, Eshell and TRAMP. Desktop downloads vs source and package channels.|
|Qt Creator / Codex [Q q1 A k1]|IDE plugins vs agent approval and sandbox configurations.|Qt installer and debugger kits vs CLI distribution and delegated command execution.|

**Investment implication.** Zed, Helix and IDEs already cover much of the proposed surface. Benchmark a controlled migration across stale analyses and dirty files before funding a new UI ecosystem. See [matrix](COMPETITIVE_MATRIX.md) for narrower feature claims and [enterprise review](ENTERPRISE_ANALYSIS.md) for policy scope.
