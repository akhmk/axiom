# Workflow failures worth testing

[Evidence](SOURCES.md) reviewed 2026-12-19. Purposeful sampling of issue titles, descriptions, discussions, maintainer documentation and independent studies. A = one anecdote, R = repeated reports of a symptom (possibly different causes), D = documented constraint, S = survey or study. No issue denominator, prevalence estimate or claim that a reported bug persists in the latest build. Severity is a planning judgment based on the affected task. High blocks work or risks disclosure or data loss, medium costs repeated effort. Responses include available workarounds and suggested mitigations, with no claim that every product supplies them.

|Symptom and evidence|Affected users and severity|Existing response and residual cost|AXIOM experiment and feasibility|Commercial relevance hypothesis|
|---|---|---|---|---|
|Slow startup R [p1 p1.2]|Frequent project switchers, medium|Clean profiles isolate plugins, core regressions remain possible.|High. Trace shell, buffer, usable input and deferred work separately.|Daily trial conversion|
|RAM pressure R [p3 p3.1]|Rust laptops, high|Exclude crates or reduce server features, lose coverage.|Medium. Budget retained snapshots and report helper RSS separately. Cannot bound arbitrary servers internally.|Hardware fleet fit|
|Watcher CPU R [p2 p2.1]|Generated trees, high during storms|Exclude output directories, risk stale results.|High. Coalesce events, reconcile after overflow, test deletes.|Build responsiveness|
|Battery drain R [y12 y12.1]|Mobile users, medium|Disable chat or background work, uncertain attribution.|Medium. Sleep idle compositor, compare joules per task on one laptop.|Mobile retention|
|Typing stalls R [p8 p8.1], independent historical method [x2]|Interactive users, high|Disable expensive panes, sacrifice visibility.|Medium. Isolate viewport work and replay keystrokes under churn.|Perceived quality|
|Extension host failure A [y13]|Plugin-heavy teams, high|Disable or bisect, shared host restart disrupts peers.|Medium. Quotas and recoverable workers, measure cost per worker.|Support load|
|Large repository file lookup A [k16]|Monorepo navigators, high|Limit workspace scope, miss matches.|High. Cancellable name index plus streamed results, verify ignored paths.|Large team adoption|
|Workspace loading delay R [a10 a10.1]|Rust users, high|Wait or pin server, initial work still cold.|Medium. Expose progress and stale results, compare first useful query with convergence.|Time to productivity|
|SSH reconnect failure R [p4 p4.2]|Remote teams, high|Reload and reconnect, state reconciliation unclear.|Low initially. Versioned local draft and resumption handshake, fault-test before shipping remote writes.|Remote team viability|
|Configuration churn A [p9]|Neovim plugin users, medium|Pin plugin, defer fixes.|High. Version schema, preview migration and revert settings.|Switching cost|
|Unbound breakpoints A [p6.1], troubleshooting [p6]|JS debugger users, high|Check launch mapping and source maps. Adapter behavior varies.|Medium. Expose verified breakpoint state and adapter trace with redaction.|Professional credibility|
|Server crash R [y14 y14.1]|Rust users, high|Restart or switch toolchains, lose analysis state.|High for containment. Backoff, cancel stale requests and resync unsaved versions.|Lower support volume|
|Plugin compatibility D [d9] and churn [p9.1]|Teams upgrading editors, high|Freeze versions or replace plugins, test matrix grows.|Medium. Contract fixtures and compatibility declarations.|Ecosystem migration|
|Marketplace lock-in D [p13.1 d9], discussion [p13]|Fork adopters, high|Use alternative registries, coverage and redistribution rights vary.|Medium. Open package format, import permitted settings only.|Reduces procurement risk|
|Usage costs A [y11], plan terms [G2 k18]|Subscribers and budget owners, medium|Use plan dashboards, price changes and variable tasks remain.|Medium. Local usage records and hard preauthorization when price known. Disable metered paths under strict unknown-cost policy.|Predictable spending|
|Unexpected edits A [p7]|Agent users, high|Review diffs or restore checkpoint [k15], dirty work may overlap.|Medium. Require staged plans and explicit merge against current revisions.|Review trust|
|Privacy and trust S [p11.2], documented limits [b4]|Sensitive repositories, high|Exclusions and policy, indirect context still needs review.|Medium. Deny egress by default and test synthetic markers in all managed sinks.|Procurement gate|
|Policy rollout friction R [p14 p14.2]|Endpoint teams, medium|Pin versions and test policies, diagnostic mismatches remain.|High. Explain effective rule and simulate rollouts on inventory.|Administrator time|
|Screen reader barriers R [p5 p5.1]|NVDA users, high|Adjust verbosity and focus, inconsistent announcements remain.|Medium. Structured text ranges and focus tests with real assistive users.|Independent access|
|IME and OS differences A [u14], terminal mappings [x7]|Multilingual users, high|Remap keys, composition still platform-specific.|Medium. Preserve preedit, test native composition, scaling and terminal backends independently.|Regional adoption|

## What evidence changes a decision

The Stack Overflow survey [p11.2] captures reported sentiment. METR [p12] found longer completion time with early-2025 tools for its experienced maintainers even though respondents expected benefits. Neither establishes current agent productivity or addressable demand. Dan Luu [x2] illustrates external latency observation and hardware confounding. None measures AXIOM.

Start with five maintainers, two assistive-technology users and three administrators, with consent and synthetic repositories. Log last incident, recovery minutes, recurrence per user-week and whether it changed a purchase or tool decision. Deduplicate by build, root cause and workload. Prioritize data safety irrespective of frequency. Promote any other pain to roadmap acceleration only after reproducing it on a pinned profile or hearing the same material cost from three independent participants.
