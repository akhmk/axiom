# Commercial strategy • hypotheses for validation

**Conditional investment.** Fund evidence on safe changes first. Competitors already offer free editing, deep IDE analysis, managed plugins and parallel agents. [Competitive evidence](../research/COMPETITIVE_ANALYSIS.md) establishes alternatives, not willingness to switch or pay. No TAM, revenue forecast or pricing commitment follows from this research.

## Licensing options

The repository already contains an [MIT license](../../LICENSE) from upstream commit 53cb2cd. It remains unchanged and is the current baseline. Other options below describe possible future decisions only. Any change requires rights-holder authorization and review of existing grants and contributions.

|Path|Consequences and decision conditions|
|---|---|
|[Apache 2.0](https://www.apache.org/licenses/LICENSE-2.0) [R10]|Permissive redistribution with an explicit contributor patent grant and termination conditions. Preserve required notices, mark modifications and handle NOTICE where applicable. Facilitates proprietary forks. Leading candidate if adoption and enterprise clarity dominate.|
|[MIT](https://opensource.org/license/mit) [R11]|Short permissive terms with copyright and permission notice retention. No express patent grant in the text. Attractive for SDK examples, with fewer obligations on downstream modifications.|
|[MPL 2.0](https://www.mozilla.org/en-US/MPL/2.0/FAQ/) [R9]|File-level obligations for distributed covered code, including availability of covered modifications. Larger works may combine other licenses subject to conditions. More compliance tracking, stronger return of changes to covered files.|
|Open core|License editor, offline intelligence, policy evaluator, verification tools and package format openly. Reserve optional fleet dashboard, hosted collaboration or support services. Requires clean module boundaries, documented APIs and sustainable free maintenance. Divergent incentives can damage contributor trust.|

Do not select a license in Phase 01. Obtain legal review before accepting external contributions or distributing binaries. Inventory fonts, grammars, bundled tools, protocol schemas, icons, trademarks, examples and transitive components individually. GPUI has its own license and asset notices [T24]. Do not infer permission to reuse an editor, marketplace or proprietary extension from an upstream framework license [p13.1 d9]. Keep an attribution manifest, auditable provenance and replacement path.

## Customer and ecosystem

- Start with Rust maintainers. Offer a reversible side-by-side trial with existing folders, Git, local servers, familiar motions and an import report. Respect editor-specific settings only when semantics are understood. Publish task recordings, raw benchmarks and failure cases with permission.
- Retain users through reliable daily work. Measure first correct change, week-four active use, number of fallbacks to another editor and top missing integrations. Avoid dependency on another vendor's marketplace.
- Recruit plugin authors after stable contracts. Supply small examples, offline testing, API compatibility checks, transparent review, package signing and private distribution. Measure time to first working plugin, rejected updates and maintainer support hours. Pilot grants only with identified funding.
- Publish design proposals and decisions. Require independent review of trust boundaries before release. Use maintainer nominations, conflict disclosure, documented appeals, security contact and coordinated patch process. Prefer contribution sign-off over a broad rights assignment unless a future licensing decision justifies one. Establish a second release maintainer before broad distribution.

## Revenue experiments

|Offer|Buyer value|Cost and falsification|
|---|---|---|
|Support and long-term servicing|Procurement wants predictable patch response and migration help.|Backport, OS lab and on-call load. Decline support windows that a single maintainer cannot staff.|
|Self-hosted administration|Platform teams want private catalogs, staged deployment and reproducible evidence.|Directory integrations, migrations and disconnected support. Stop if pilots cannot reduce operating time or customers require central source ingestion.|
|Optional hosted collaboration|Teams may pay for shared review sessions and managed availability.|Network, incident response, residency and storage. Validate separately after local-first product fit. No core dependency.|
|Enterprise enablement|Paid deployment, approved language packs and training.|Services can displace engineering time. Cap pilot labor and track reusable work.|

Model monthly contribution per customer as collected fees less compute, distribution, support hours × loaded rate, third-party fees and expected servicing reserve. Break-even customer count is fixed monthly costs divided by positive contribution, rounded up. Fixed costs include engineering, testing hardware, signing, accessibility work, legal review and release maintenance. Stress-test doubled support hours, loss of largest customer and an emergency security release. Do not count volunteers as committed capacity.

**Decision gates, proposed.** Interview ten maintainers and five administrators. Seek five independent reports of costly cross-file recovery and three teams willing to test governed offline deployment. After a working pilot, require at least six of twelve evaluators using it weekly at week four and two credible paid support or management pilot commitments with positive contribution under stress. Otherwise narrow to tooling, revise the target segment or stop investment. No outreach or commitments made here.

## Name risk

[Axiom](https://axiom.co/) [R12] is already used by a developer-facing data platform. Search discoverability and confusion are material concerns even before any legal assessment. **AXIOM is a working name only.** Follow [USPTO clearance guidance](https://www.uspto.gov/trademarks/search/comprehensive-clearance-search-similar-trademarks) [R13]. Commission jurisdiction-specific similarity and common-law searches including software and service classes, check package names, domains, app stores and company registries, and shortlist alternatives before public branding. No clearance or rights conclusion.
