# Component contracts and resource ownership

Module names denote responsibilities. Introduce them only with their first consumer. Foreground means one serialized owner, distinct from the OS thread performing I/O.

|Owner / lifetime|Input → output|Exclusive resources and failure behavior|
|---|---|---|
|Platform / application|native transitions → logical input|Windows, clipboard, IME, focus and assistive adapters on UI thread. Discard dead window IDs.|
|View / pane|snapshot and geometry → scene, hit map|Selections, scroll, folds and preedit per pane. Reproject edits or invalidate.|
|Core / workspace|checked command → next generation and delta|Document catalog, history roots and revision issuance. No callbacks or I/O.|
|Coordinator / workspace|intent and result → invocation, plan, publication|Owns current root, capabilities and pending requests. Only caller that can publish.|
|Storage worker / volume|authorized save → outcome|Staging files, manifest and progress. Serialize overlapping paths. Preserve recovery images on failure.|
|Tools / session|snapshot deltas → facts or proposals|One supervisor per child owns pipes, deadlines and restart state. No document handles.|
|Index / workspace|changes → queryable generation|One writer per cache. Immutable query results. Drop and rebuild incompatible shards.|
|Renderer / device|visible runs → submitted frame|UI owns surface and device lifecycle, workers return CPU layout. Discard stale atlases.|
|Broker / application|effect request → denied, grant or receipt|Policy snapshot, child handles, revocation and audit. Workspace and principal scope on every request.|
|Optional hosts / activation|restricted input → events and proposals|Per-principal quotas and identity. A failed host loses its grants.|

A snapshot names workspace, generation and immutable document roots. A delta names base and successor, changed ranges and optional history group. A job ticket adds input versions, workspace epoch, config digest, provider instance and cancellation generation. A receipt identifies effect, result and policy version. Keep OS handles and credentials outside messages. Resolve IDs through the owner and reject recycled IDs or stale epochs.

## Professional tools at M4

- **Tasks and tests.** Parse descriptors as data. Resolve approved executable, argv, cwd, selected environment and target. Show execution scope including build scripts. Capture bounded output with truncation markers, separate structured test events and source locations. Stop the supervised tree on cancellation. A shell is an explicit high-authority task.
- **Terminal.** PTY or ConPTY owner drains bytes into a bounded scrollback grid via an evaluated alacritty_terminal adapter. Coalesce redraws and resize events. Restrict escape-driven links, clipboard and file actions. Provide accessible line output. Disconnect closes streams and preserves exit status. Terminal cells never become document offsets.
- **Debug.** DAP supervisor negotiates initialize, launch/attach, breakpoint changes, configuration completion when supported, stopped events, stack inspection and terminate/disconnect. Bind handles to stop epoch, map remote paths explicitly, display unverified breakpoints. Gate evaluation, terminal requests and attachment individually. Never silently relaunch.
- **Git.** Begin with read-only status via approved Git tooling with external helpers and automatic hooks constrained or disabled. Compare gix later. Separate worktree, buffer, HEAD and index identities. Stage explicit hunks only against a verified index and displayed disk bytes. Re-read after interference. Undo in the editor never rewinds Git.
