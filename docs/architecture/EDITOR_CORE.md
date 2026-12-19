# Editor core

## State and transition rules

A workspace generation maps DocumentId to immutable document state. DocumentId is a session-unique opaque identity, independent of path, shared by panes. BufferId identifies an incarnation of its text storage. Reload from unrelated backing creates a fresh BufferId. Revision increases on every publication affecting that document, including undo and reload. Never reuse an old revision even when bytes match. Reopen after close allocates new IDs. Bind every offset to a snapshot token (document, buffer, revision). File identity and save acknowledgements belong to the host.

Lifecycle is loading → ready or read-only → closing → retired. Untitled starts ready. Dirty, conflict and saving are orthogonal. A close with pending edits requires save, retained recovery or explicit discard. Last view close releases foreground ownership after pending saves are reconciled. Cancel subscribers. Old readers may finish on leased snapshots but cannot resurrect state.

A cursor is a collapsed selection. An oriented selection carries anchor, head and left/right insertion affinity. Preferred display x and primary selection ID belong to the view. Convert a rectangle to explicit per-row ranges from one layout generation before editing. Sort by start/end, deduplicate identical operations, merge overlapping deletion ranges, preserve adjacent independent selections and map the primary through merges. Reject overlapping replacements and distinct insertions at one point unless a command specifies a total order and combines them before submission.

## One example

For ABCDEF, replace [1,3) with x and insert ! at offset 5 in the same base. Apply from highest offset down to yield AxDE!F. The original anchor at 5 moves to 4 with left affinity or 5 with right affinity. Capture removed slices and inverse ranges in successor coordinates. Positions within removed text snap to the chosen edge of replacement. Update every attached view using this mapping, then normalize interactive carets to grapheme boundaries.

## Publication

1. Resolve command against explicit context. Verify permission in host, editable state, matching snapshot, valid spans and resource reservation. Invalid input changes nothing.
2. Prepare ChangeSet with sorted non-overlapping base ranges, inserted UTF-8, retained originals and resulting selection hints. Compute candidate and inverse privately. Large changes prepare off thread with bounded leases.
3. Foreground compares preconditions and publishes a new immutable root in one transition. Only changed entries are replaced. Reuse unchanged snapshots. Queue one ordered change notice per generation with per-document deltas. Subscribers missing an event request a current snapshot.
4. Group consecutive typing only with unchanged origin, mode, continuous caret progression and no intervening external or explicit boundary. Composition commit, paste, macro transaction and refactor each close the previous group. Workspace history is a branching sequence of groups, with document IDs and inverse maps. Undo targets latest group on active branch. Redo follows selected successor. New work after undo retains alternatives within retention budget. Unsupported selective undo requires a reviewed inverse.
5. Compare current bytes and metadata to last saved baseline to determine cleanliness. Structural identity can short-circuit equality. Otherwise report possibly dirty until verified asynchronously. Changes to save status never reset revision.

Headless tests drive the same command reducer as graphical input and assert text, history, selection maps, failure and notice order. External effects and command resolution are defined in [commands](COMMAND_ENGINE.md) and [transactions](TRANSACTION_ENGINE.md).
