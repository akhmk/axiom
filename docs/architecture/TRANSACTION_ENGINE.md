# Workspace transactions

**Guarantee.** Within one workspace owner, readers acquire an old or new complete generation. Explicit save to ordinary files consists of individually observable steps. Uncooperative processes may race final checks. A journal improves recovery, it cannot make arbitrary filesystem operations serializable or universally power-loss safe.

## Identity and plan

Use a unique transaction ID plus increasing attempt, workspace epoch, origin, base generation, document revisions, complete semantic read dependencies, file and parent identities, absent-name assertions, metadata, encoding, disk digests, dirty drafts, normalized changes, validation recipe, grants and dependency groups. A new attempt invalidates prior receipts. Treat absent, empty, unreadable and unknown as distinct. No-op resources leave the write set. New files, tombstones and renames first affect a virtual catalog. Keep DocumentId on verified rename. A deletion never silently discards a draft.

```mermaid
stateDiagram-v2
  [*] --> Proposed
  Proposed --> Review
  Review --> Validating
  Validating --> Approved
  Validating --> Review
  Approved --> Published
  Approved --> Conflict
  Review --> Aborted
  Conflict --> Proposed
  Published --> Preparing
  Preparing --> Saving
  Preparing --> Published
  Saving --> Recorded
  Saving --> Reconcile
  Reconcile --> Recorded
  Reconcile --> Conflict
```

- Separate groups by dependency. Collapse cycles. Selecting a dependent includes prerequisites after confirmation. Removing one invalidates dependents. Any modification invalidates tests and approval. Run authorized validators on disposable candidate including drafts, never on the live tree. Distinguish passed, failed, timed out and skipped. Require mandatory checks and final human approval bound to exact plan, tool versions, policy and inputs.
- Abort before publication releases leases and scratch. Serialize foreground writers. Compare revisions, catalog and configuration at publication, reject stale or overlapping proposals. Initially invalidate on any workspace generation change for cross-file plans. Publish an immutable catalog and single history group. No implicit save. Undo and redo create guarded new revisions. After intervening edits, offer a reviewed three-way inverse. Git index changes, network effects and test side effects have no implied inverse.
- Saving displays the exact dirty content, including edits pre-existing the plan. Reserve path sets in deterministic order. Later typing may continue against the live root. Acknowledge only the captured versions, leave newer edits dirty. A cancellation after first publication never masquerades as abort.

## Disk protocol

M2 supports replacement of regular local single-link files on known volumes. M6 adds explicitly verified multi-file support. Deny uncertain aliases, links, reparse points, unsupported metadata, sync/network roots, cross-volume operations and unverified durability profiles for managed publication. Offer preview and explicit export. No global snapshot of unrelated disk files is assumed.

1. Preflight permissions, metadata preservation, available space and capability of the target filesystem. Stage exact bytes privately on target volume. Record protected original, dirty and candidate images and a versioned write-ahead intent before touching originals. Flush data and manifest plus directory entries where supported. On any failure before intent, leave originals untouched. Capacity check cannot eliminate later disk-full errors.
2. Reopen through validated parents. Compare identity, bytes and effective grant at each effect. For replacements use verified platform primitives. For create require no-replace semantics. For delete move to protected same-volume quarantine after review. For rename require same volume, source match and absent destination, tracking both names and identity as one operation. Reject case-only, cyclic, overlapping rename/edit or unsupported no-clobber plans initially. Never simulate a move using delete then copy.
3. Flush per supported platform, persist progress, verify resulting state and commit completion record. Keep recovery images through acknowledgement. If permissions, locks, storage, verification or revocation interrupt the sequence, stop, retain intent and surface reconciliation before another write. Never depend on the last progress bit.
4. At restart, validate manifest and recovery material, then classify each path against before/after identities and content including absence. Treat rename pairs and quarantine as linked constraints. Unexpected parent, duplicate identity, missing evidence or third content forces review. All-before allows abandoning disk attempt while preserving drafts. All-after allows verification and finalization. Mixed results require reviewed resume or compensating plan with fresh preconditions. Re-running observation changes nothing. Never automatically restore over external content.

A full database WAL would protect only its own records. Prefer a small immutable intent plus checksummed progress records and staged files. [Linux rename](https://man7.org/linux/man-pages/man2/rename.2.html) and [Windows ReplaceFileW](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-replacefilew) have different failure semantics. If strict exclusion is required but unavailable, refuse the operation. Validate on each target including abrupt process exit and separate durability tests. The [model](../../experiments/phase-02/recovery.mjs) covers ordinary pairs only.

## History across restarts

Persist a local transaction record keyed by ID and attempt, with parent group, schema, approved plan fingerprint, affected identities, image references, validation summary, policy epoch and last durable phase. Recovery owns these records separately from diagnostic logs. An in-memory publication is immediately visible but only recoverable through the last acknowledged draft checkpoint until the save intent is durable. Mark that interval in the UI. Restore a branch only after matching its base and verifying retained images. Offer a new reviewed inverse when exact replay is unsafe. After image expiry show metadata only, with no rollback claim.
