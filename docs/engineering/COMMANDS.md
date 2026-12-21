# Phase 07 • headless commands

[Design](../architecture/COMMAND_ENGINE.md) · [ADR 007](../adr/007.md) · [API](../../crates/axiom-core/src/command/mod.rs) · [cursor conventions](CURSOR_ENGINE.md)

## Host contract

For [document history](HISTORY.md), opt into Registry::with_history (56 definitions) and let Timeline own the writer and sessions. Route edits and traversal through that owner. The standalone registry provides 54 definitions and the Phase 07 receipt contract.

One trusted host owns the writer and one Session per view. Share a read-only Registry. Supply the existing SelectionSet, the effective intersection of grants in Access and the host-authenticated Source. Default grants deny everything. Session owns selection and mode changes. Use remap with paired snapshots and the delta after another view writes. Discard the session when closing a view or switching principals. No command opens a file, runs a process, communicates with a service or changes another document.

1. Resolve a static definition, check schema and bounded arguments. The host captures a Stamp containing the precise Version, view incarnation and state epoch. Only immediate trusted input uses dispatch with fresh state.
2. Use availability to filter discovery and key candidates, then prepare for side-effect-free admission. Failure distinguishes malformed and unknown IDs, unsupported schemas, denial, disabled configuration, unavailable state, invalid arguments, stale scope and resource limits. Plan holds an intent and effect description. Exact target validation occurs at execution. The writer independently verifies permission and calculates the byte edits.
3. At apply, recheck the original stamp, grants, document writability and restrictions. All commands require read and interaction privileges. Edit effects also require write. A blocked ID remains blocked through shortcuts, repetition, composition and macro playback. Agent and Extension sources are denied unconditionally. Host policy refresh invalidates pending work even if effective rights return to their prior values.
4. Calculate motion on a separate checked selection set. Use Phase 06 EditingPlan and one Phase 05 batch for a text mutation. Validate the successor before publication. An individual returned error preserves document and interaction state. Diagnostics may remember an attempted ID. Resource exhaustion at allocator level may abort.
5. Return one terminal Receipt or Failure. No-op successes have changed=false. Sequence callbacks receive receipts in commit order under exclusive borrows. There is no global observer or event queue. A trusted callback must neither panic nor retain unbounded results. A callback failure cannot reverse an earlier commit.

A successful text change supplies one Phase 08 group keyed by the resulting stamp, original shared snapshot, before and after selections, delta, command and route. The host can obtain removed bytes from that root and inserted bytes from the corresponding successor. Drop the receipt immediately unless a bounded history owner needs it. Never forward a History or a snapshot outside the trusted host. View and mode transitions have no text history. Persistence, generalized transactions and undo are separate.

## Discovery and input

[Definitions](../../crates/axiom-core/src/command/registry.rs) are authoritative. Registry::commands enumerates 54 implemented, visible, synchronous commands in lexical order. Titles double as English accessible labels. Use stable IDs for localization and their middle segment as category. IDs are at most 128 ASCII bytes and consist of two or more dotted segments matching `[a-z][a-z0-9_]*`. No normalization, replacement or shadowing. The view command editor.selection.to uses the same logical position argument as editor.cursor.to and keeps the anchor fixed. The host owns editor and all non-extension namespaces. Only the verified owner may reserve ext.publisher.package.name through the trusted host. Reservations are inert. Expire the unique host generation after all borrowing sessions end. Total index capacity is 16,384. Validate manifests and verified publisher identity outside this API.

[Envelope](../../crates/axiom-core/src/command/wire.rs) is a borrowed schema-one transport boundary. A future adapter must bound framing before allocation, match request_id to its original host ticket, reject unknown outer fields and keep source, grants and cancellation outside the payload. Decode ordered fields exactly. Empty accepts none. Text takes text as UTF-8. Numeric fields use unsigned decimal ASCII for byte, selection index or line followed by scalar. Index maps into the stamped normalized set. Edge takes start, end, anchor or head. Mode takes insert, normal, visual or command. No arbitrary JSON, narrowing or extra fields. Reject unknown IDs, duplicate fields, invalid UTF-8 and unsupported majors. Breaking changes require a new major. No deprecated IDs yet. Keep a deprecated major explicit during migration and fail closed on removal. Internal Rust types carry no external ABI guarantee.

- 14 cursor commands cover graphemes, vertical motion, identifier and subword edges, line start/end, first nonblank, document edges and exact scalar positions. 18 selection commands extend in 13 directions, select identifier, line or document, reverse or collapse. Identifier joins underscore. Subword treats underscore and hyphen as separators. Phase 06 controls Unicode, preferred columns and merging.
- Eight multicursor commands add, remove, clear secondary, set primary and find next, previous, all or skip. Literal search wraps and matches exact case. All normal movement and editing applies to the normalized set.
- Eleven text commands insert, replace, delete selections, erase a grapheme or identifier segment either way, insert newline or tab, delete logical lines and duplicate. Insert replaces selected text. Replace requires every target nonempty. Delete ignores carets. One erase prioritizes selected ranges. Counted erase on carets computes motion ranges before one deletion. Counted erase over nonempty ranges and mixed caret/range duplication are unsupported. Newlines follow the primary line, then its predecessor, then LF. Line deletion includes any following terminator. The final empty line alone is a no-op. Duplicate inserts after the selected range or copies whole lines for carets, supplying a separator for an unterminated final line.
- Two mode commands push a different non-default mode or pop back to the previous one. Conventional is the base. A command prompt must exit before another push. Maximum depth eight. This is routing state, with no implicit Vim semantics.

## Replay and shortcuts

[Sequences](../../crates/axiom-core/src/command/replay.rs) execute left to right. Default count one, maximum 10,000, zero invalid. Counted movement and erase share cursor motion limits. Counted inserts repeat a bounded payload once per target. Text arguments including expansion and aggregate duplicate material are separately capped at 1 MiB. Buffer admission still applies. A sequence has at most 256 steps and 10,000 total counts. Depth one, no scripts, branching or nested calls. Each step sees the preceding result. Reject captured coordinates or IDs after scope change. Stop at first error and report the committed prefix. Atomic requests with multiple calls fail before execution. A single operator plus motion or multicursor batch is atomic.

Last admitted attempt, success, document mutation and effective repeat candidate are separate. Only argument-free non-mode commands are recordable or repeatable. In particular free text, occurrence literals, IDs and absolute positions never enter the repeat slot or macro. Recording rejects nonrecordable calls before effects. Record successful steps including no-ops. Imported macros undergo the same schema checks and total limits. No macro invocation opcode. Playback during recording fails. Playback checks permissions on every step and does not overwrite the repeat candidate.

[Bindings](../../crates/axiom-core/src/command/keys.rs) exclude denied candidates before resolving argument-free actions by focused control, then mode, then user, permitted workspace, organization, extension and built-in order. Workspace and extension mappings are restricted to view effects. Equal ranks conflict without replacing existing definitions. Use one resolver per stream. Up to 4,096 mappings of one to four logical, named or physical strokes. Poll tick with monotonic milliseconds before each press. A longer prefix waits 1–60,000 ms as configured. Timeout picks an exact shorter match or cancels. Mismatch clears the prefix. Escape and focus loss cancel. The native adapter must protect IME, ordinary typing, OS and accessibility shortcuts, cancel pending input on context changes and resubmit a match through dispatch. Key precedence never grants capabilities.

For delayed work the host owns request correlation and scheduling. Plan::defer binds a Budget and a positive unit count to the original intent. Retain the [one-shot Pending handle](../../crates/axiom-core/src/command/pending.rs) in the host. Give a trusted worker only a Progress clone. It coalesces monotonically increasing reports into one counter. Polling 100% conveys no authority. Pending::complete consumes the handle, propagates prerequisite failure and re-enters apply on success. Dropping the handle discards the intent. Cancellation requests and deadlines are cooperative at admission, between steps and before checked edit application. A terminal Cancelled or Timeout confirms rejection of that step. No interruption inside a long scan or committed batch. Provide deadlines for untrusted workloads. No background scheduler or persistent macro storage.

## Verification and limits

See [golden cases](../../crates/axiom-core/tests/commands.rs), [flat model](../../crates/axiom-core/tests/command_model.rs) and [benchmark commands](BENCHMARKING.md). Seed 7007 drives 512 histories of up to 48 steps against flat Unicode grapheme indices and String operations plus 512 identifier cases. The model covers a subset of commands. The integration catalogue dispatches every definition.

Use [isolated probes](../../experiments/phase-05/README.md) with the [command target](../../experiments/phase-07/fuzz.rs), command_model.rs beside main, seed 7007 and max_len 192. The final Windows release run at 1c0b9f2 completed 141,261 inputs in 61 s, peak RSS 31 MiB, no failure. libFuzzer used native coverage without a memory sanitizer. No long campaign or independent security audit. Earlier development runs completed 179,390 and 180,721 inputs respectively.

Windows 11 build 26300, i5-12450H, 8 cores / 12 threads, about 16 GiB, x64 MSVC Rust 1.100.1 release. Initial measurements on 2026-12-19 at ba9f4db before filtering shortcut candidates by grant. One standard and one stress session. No thermal, power or background control. These component timings include no UI. The provisional dispatch-only p95 allocation is [0.5 ms](../architecture/PERFORMANCE_BUDGETS.md). Combined edit paths include other costs. Near-clock-resolution values have limited precision.

|Operation|Median µs|p95 µs|p99 µs|Units/s|
|---|---:|---:|---:|---:|
|100 built-in lookups among 100 entries|14.8|16|16.5|8,739,731|
|100 among 1,000|6.5|17.1|26.1|9,271,879|
|100 among 10,000|7.3|9.7|11.2|13,179,224|
|100 argument checks|0.3|0.4|0.4|317,863,954|
|100 admissions|13.7|24.1|34.4|6,221,730|
|100 denials|18.2|28.7|37.2|5,107,539|
|100 key matches|2|2.9|3.1|46,121,207|
|No-op dispatch|0.3|0.5|0.7|3,114,295|
|Move|0.3|0.5|0.6|3,011,141|
|Extend|0.3|0.4|0.5|3,022,974|
|Insert|1.1|1.3|1.4|882,535|
|Two-step sequence|0.6|1.3|1.4|1,341,922|
|Two-step macro|0.9|1.6|1.7|944,644|
|Insert at 1,000 carets|775.65|1,569.1|n/a|1,100,833|

The lookup order and scheduler noise preclude a speedup claim. Synthetic reservation lookup medians per 100 were 18.3, 30.5 and 41.95 µs respectively. [Allocator probe](../../experiments/phase-07/allocations.rs) on the two-byte fixture measured 61 requests / 4,998 bytes for the registry, zero for preparation, two / 112 bytes for applying movement and ten / 1,400 bytes for insertion with receipt. Inline session, request, plan and receipt sizes were 256, 88, 104 and 264 bytes. No peak heap inference. Keep long literal search, adversarial grapheme scans and extreme edits off the input path until separately budgeted.

### Follow-up on 2026-12-20

An unpinned development run at 1c0b9f2 with documentation edits pending showed 2.5 µs median insertion versus the earlier 1.1 µs. Even the unchanged validation loop moved from 0.3 to 0.7 µs per 100 checks. Rebuilt clean local checkouts of ba9f4db (A) and 1c0b9f2 (B) under identical settings. Four standard pairs AB, BA, BA, AB with child affinity mask 1 after launch. Same uncontrolled device. All samples retained locally. The following ranges are across B sessions.

|Operation|Median µs|p95 µs|
|---|---:|---:|
|100 key matches|5.6|6.1–6.5|
|100 admissions|30.8–31.5|32.8–34.8|
|Move|0.4–0.7|0.7–0.8|
|Insert|2.4–2.5|2.6–3.1|
|Two-step macro|0.8–1.5|1.4–1.7|
|Insert at 1,000 carets|1,343.4–1,377.45|2,627.3–5,777.9|

Key matching now checks effective grants and availability before selecting a winner. The measured median rose from 4.6 to 5.6 µs per 100 in every pair, about 10 ns per match. Keep the check to prevent a denied override from masking an allowed binding. A's insertion medians were 1.5–2.5 µs and 1,340–1,398.65 µs respectively. The earlier insertion shift did not reproduce consistently. Unchanged registry lookup at 1,000 entries rose over 5% in three pairs but varied in the fourth. No causal conclusion. Stress B at 10,000 entries measured 16.2/17.0/24.7 µs per 100 successful lookups at p50/p95/p99. Allocation counts reproduced. No controlled baseline or latency certification.

External execution, native key translation, visual navigation, assistive validation, syntax targets, semantic scopes, transaction previews and policy distribution remain future host responsibilities. Semantic providers must return stamped ranges through the checked selection API. Multiple documents require separate reviewed transactions. No command-level check confines malicious native code with direct access to the writer.
