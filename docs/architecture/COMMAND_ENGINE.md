# Command engine

A registry entry has stable namespaced ID and schema major, typed arguments, applicable contexts, label and accessible description, required capabilities, purity, undo grouping and cancellation mode. Host reserves core IDs. Reject duplicate registration. Namespace extensions by verified publisher/package and expire registrations with their generation. Keep keymaps separate. Example document.rename_symbol@1 accepts target anchor, new identifier and scope, returning a proposal handle.

## Input resolution

1. Normalize physical scan code, logical key, modifiers, pointer gesture and focus separately. Native text commit is a distinct event. While composing, IME gets editing keys first. Reserve OS and assistive shortcuts. Ignore global text-producing bindings in text input unless explicitly scoped.
2. Resolve focused control, pane mode, workspace and global contexts in descending specificity. Within one context evaluate authorized user overrides, permitted workspace bindings, administrator and organization defaults, explicitly enabled extension defaults then built-ins. Mandatory constraints filter candidates first. Workspace settings cannot bind privileged actions or suppress security prompts. Same-rank ties are configuration errors, retain prior valid map.
3. Prefix ambiguity shows continuations. On configurable timeout execute the exact shorter match if present, otherwise cancel with feedback. Escape cancels pending chords. Never buffer normal typing for a shortcut in insert mode. Re-evaluate focus and policy before execution.
4. Standard editing, Vim-compatible normal/insert/visual/operator-pending subset and Semantic Mode share the registry. Enter a mode by explicit command. Escape leaves nested selection or prompt before returning to previous mode. Publish a tested compatibility list. Do not promise complete Vimscript emulation.
5. Menus, mouse gestures, command palette, assistive actions, macros and programmatic adapters submit the same validated invocation with host-assigned origin. No artificial keystroke replay. Every shipped action has keyboard and pointer access.

## Execution

Capture workspace, active pane, selection set, base revisions, effective mode, policy digest and actual principal. Resolve typed stages (selection → object set → filtered scope → action → candidate). Reject stage mismatch before effects. Pure navigation yields view changes. Local edits yield one checked change set. Complex edits yield a transaction plan. External actions request broker approval at execution. Return Applied with revision, Pending with cancellable ticket, Preview, Denied, Conflict, Unsupported or Failed. Cancellation is safe before publication, then offer guarded undo. No automatic retry of side effects.

Record macros as parameterized command IDs, schema versions and explicit inputs. Limit recursion, expansion count, execution time and output. Re-resolve objects at playback, use one candidate for composed writes, stop on scope drift, denied step or unsupported external action. Do not record secrets or approvals. Headless golden tests assert resolution, result, authority trace, history grouping and cancellation across all routes.
