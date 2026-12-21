# Risk register • initial judgment

Likelihood and impact H/M/L are ordinal estimates before mitigations, not measured probabilities. H likelihood means expected recurring pressure, M credible under common conditions, L requires unusual events. H impact blocks release, safety or viability. M degrades a major workflow, L localized. ★ requires early evidence. M numbers are [milestones](../../ROADMAP.md). One accountable lead per row, even if one person fills multiple roles. Reassess after each gate and any incident.

|Risk|Likelihood / impact|Lead and dependency|Mitigation|Verification or stop signal|
|---|---|---|---|---|
|★ Misrouted native action or data loss|M/H|Desktop, ADR 022|Isolate modal focus, validate the action and generation, create only fresh Save As destinations, avoid clipboard polling.|Stop on ambient clipboard reads, stale close, hidden activation, inaccessible choices or unbounded OS latency.|
|★ Inaccurate hit map or device loss|M/H|Desktop, ADR 021|Reject stale projections and oversized paragraphs. Retain CPU ownership through bounded retries.|Stop adoption on lost edits, inaccessible text, driver failure, or repeated startup and memory overruns. Require E3.|
|Unresponsive worker or late durable completion|M/H|Host, M2f, ADR 020|Reserve capacity, limit scopes, validate stamped replies and drain the ordered writer.|Block unattended use on ambiguous effects, abandoned receipts or failure to preserve recovery. Measure long OS waits and capture spikes.|
|Local replacement and recovery|M/H|Storage, host policy and ADR 019|Restrict to approved local paths and private keyed slots. Revalidate before effects. Expose uncertainty.|Stop unattended writes on unverifiable ACLs, hostile paths, replacement mismatch or lost leases. Repeat native crash schedules.|
|Whole-image pressure|H/H|Storage and future scheduling|Admission caps, early checkpoints and explicit quota errors|Measure write amplification, memory peaks and missed 5 s targets on a dedicated volume before UI use.|
|★ Scope expansion|H/H|Product M1, PRD|One Rust workflow, explicit deferrals, change budget|Stop additions that cannot name a displaced item and gate|
|★ Solo capacity|H/H|Lead M1, availability|One active milestone, timebox experiments, recruit reviewer|Review actual days and maintenance reserve every gate. Cut optional scope on two consecutive overruns|
|★ GUI lock-in|H/H|UI M1, toolchains|Compare GPUI and lower stack with same input trace|Reject permanent platform fork or inaccessible caret|
|★ Cross-platform drift|H/H|UI M1–3, OS lab|Native event contracts, supported platform matrix|IME, DPI, clipboard, device loss, translated and mirrored focus suite per target|
|Stale or unauthorized command replay|M/H|Core M2, host adapters|[View stamps and host grants](COMMANDS.md), one-shot completion, bounded text-free replay|Revoke a grant during a chord, macro or pending operation. Any subsequent protected write blocks release.|
|Deleted text retention or stale checkpoint|H/H|Core and host M2, protected local storage|[Opt-in bounded history](HISTORY.md), verified identities, two independent slots, explicit pruning|Block production persistence without protection or when interrupted writes destroy the last valid generation|
|★ Text corruption|M/H|Core M1–2, reference oracle|Immutable versions, explicit encodings, differential tests|Any failed round trip blocks merge|
|★ Unicode errors|H/H|Core M1–3, segmentation and shaping|Typed offsets, grapheme corpus, composition ownership|No split graphemes in cursor fixtures, verify UTF-16 round trips and bidi selection|
|★ Accessibility debt|H/H|UI M1–3, assistive users|Expose structure and commands alongside visuals|Block GUI selection on missing range API, repeat task tests each release|
|★ Interrupted or competing writes|M/H|Storage M1–6, OS contracts|Protected recovery images, conservative publication scope|Fault all transitions and third-state races. Unknown disk content requires review|
|★ Performance regression|H/H|Performance M1 onward, lab|Budget whole process tree and observer effects|Repeat >5% regressions, stop unexplained gate failures|
|★ Overengineering|H/M|Architect M1, decisions|Concrete types, introduce boundaries for tested variation|Remove unexercised abstraction from proposals before approval|
|Language server failure|H/H|Tools M4, pinned server|Bound queues, supervisor and revision guards|Crash loops, timeouts, stale response and resync tests|
|Terminal or workspace command execution|M/H|Security M3–4, trust states|Explicit grants, safe PTY actions, project config treated as data|Zero automatic project execution on hostile fixture open|
|Semantic misidentification|H/H|Language M5, resolver|Abstain on ambiguity, bind to build config|No unrelated symbol edits in labeled tests|
|Misleading graph|H/H|Analysis M7, stable IDs|Evidence and freshness on every edge, explicit uncertainty|Compare exact incremental rebuild, labeled call precision and recall|
|AI protocol or pricing churn|H/M|Adapters M8, versioned fixtures|Optional adapters, quotas and disable switch|Replay supported revisions. Reject unknown billable work under strict policy|
|Agent disclosure or unintended writes|M/H|Security M8, OS isolation and M6|No writable live mounts, least authority, brokered egress|Zero denied actions in negative suite, independent containment review|
|Extension supply chain|M/H|Security M9, signing and isolation|Pinned artifacts, quotas, revocation drills and minimal imports|Reject tampered packages, contain failed workers and verify patch response|
|Extension adoption|H/M|Ecosystem M9, stable API|Seed useful examples and migration docs|Three independent authors complete sample plugin without internal access|
|Enterprise complexity|H/H|Admin M10, identity lab|Self-hosted optional controller, offline policy first|Simulate outages, expiry and inconsistent versions before pilots|
|★ Licensing and naming|M/H|Product M1, counsel|Working name, no borrowed assets, inventory dependencies|No distribution with unresolved rights or missing notices|
|★ Competitor network effects|H/H|Product M1 onward, pilots|Side-by-side adoption and measurable differentiated task|Apply retention and willingness gates in commercial strategy|
|Maintenance costs|H/H|Lead M4 onward, release load|Budget OS lab, support hours and security patches|Suspend expansion if stressed contribution nonpositive or patches slip|
|Remote state divergence|M/H|Remote M10, identity and snapshots|Authenticated workers, no blind replay|Disconnect, rotate grants and reconnect with divergent files|
|Release or migration failure|M/H|Release M11, signing and backups|Staged channel and recoverable data migrations|Upgrade previous supported build, interrupt, restore, verify user bytes|

First experiments in order are buffer invariants, native text and accessibility, then save failure boundaries. Commercial and rights checks are desk reviews until authorized outreach. Residual risks require a dated owner decision and explicit limitations, never silent acceptance.
