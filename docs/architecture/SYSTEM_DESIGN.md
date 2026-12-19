# System design

One local desktop process hosts a layered modular monolith. A single foreground owner per application serializes state transitions for all its windows. Each workspace has its own revision stream. Sharing the same root in another process creates an external writer. A headless driver may run that same owner without a window. No daemon, database, account, network or async runtime is necessary for opening a text buffer.

```mermaid
flowchart LR
  UI[Window or terminal] --> C[Resolve command]
  C --> O[Foreground owner]
  O --> S[Immutable generation]
  S --> V[Viewport and accessibility]
  V --> UI
  O --> Q[Bounded work queues]
  Q --> W[Trusted workers]
  W --> R[Versioned results]
  R --> O
  O --> B[Effect broker]
  B --> D[Local storage]
  B --> H[Supervised helpers]
  B --> F[Optional remote worker]
  H --> R
  F --> R
```

Arrows are runtime flow. Compile dependencies are [acyclic](DEPENDENCY_GRAPH.md). On a key press resolve intent, validate revision and authority, construct a normalized edit, publish the new state, invalidate dependent views and schedule analysis. No observer mutates state during publication. Worker responses reenter as inputs. Disk acknowledgement is a later fact. A macro, language server or AI may propose the same operation but cannot manufacture the user's authority.

## Alternatives and boundary tests

- Layers enforce an inward dependency direction. Avoid forwarding-only services. Keep related text, selection and history invariants together.
- Use typed events for invalidation, bounded messages for asynchronous crossings and direct function calls for pure transitions. A process-wide event bus obscures ordering, memory and ownership.
- Use actor-like owners only for stateful sessions with a mailbox, such as LSP. An actor per document complicates indivisible multi-document publication. Data-oriented arrays fit line metrics, glyph runs and graph edges. A global entity system adds little to ordered history.
- Introduce a process for executable third parties, existing external protocols, enforceable authority reduction, incompatible native runtimes, or demonstrated fault containment needs. Record owner, transport, latency, restart cost and actual confinement first. Plain workers suffice for trusted pure computation. No microservices for local operations.
- A worker that can block forever or allocate beyond admission limits requires a killable boundary before accepting untrusted inputs. A network service is justified only by optional remote locality or shared administration.

## Lifecycle and failure behavior

Startup loads minimum policy, recovery markers and user settings, then one viewport. Prompt on ambiguous recovery before enabling writes to affected files. Restore other tabs lazily. Trusted tools start only upon demand. During shutdown stop admission, invalidate grants, request draft checkpoint, cancel tasks, close protocols and reap processes. Show unresolved saves with retry or export. Never mark in-flight writes complete on exit.

Use errors with domain, stable code, transient/permanent/conflict classification, opaque correlation ID, recovery actions and private cause. Bound diagnostic details at source. Route retryable I/O to a user decision for writes. Display losses of capability near the relevant command. Policy denials explain the rule without revealing restricted values. Unknown mutation outcome requires reconciliation.

Contain unwinding in disposable worker entry points and discard their partial outputs. Do not resume mutation in compromised state after a core panic. Stop writes, leave journal intact and restart through recovery. Abort or OOM may prevent final cleanup. Health snapshot exposes queue watermarks, stalled sessions, cancellation age, denied work, memory estimates and device resets. Heartbeats only while active. [Persistence](PERSISTENCE.md) defines diagnostic retention.
