# Trust boundaries and execution policy

The OS, authorized device administrator, verified editor binary, native UI and local broker form the trusted computing base. Core has no ambient effect APIs by design. Modules within the desktop process share memory and privilege. A Rust module boundary aids correctness, not hostile-code containment. No guarantee against a compromised kernel or malicious local administrator.

## Principals and grants

|Boundary|Default|Mediated operation|
|---|---|---|
|File content → editor|Data only, bounded decode and plain text|Explicit view and ordinary save to selected file. Untrusted project open launches no helpers, hooks, downloaded grammars or restoration tasks.|
|Workspace → toolchain|Restricted until approved per root|Authorized server, build, shell or debugger with explicit execution profile. Reading code does not grant build-script execution.|
|Components → broker|No implicit rights from command name|Check principal, current session, roots, resource identity, operation, bytes, expiry, destination, policy epoch and remaining quota.|
|Guest → host|No inherited rights|Checked handles for permitted imports. No raw OS objects in guest API.|
|Agent or MCP → project|No live write authority|Scoped staging and explicit submission. Server instructions never change permissions.|
|Worker → network|Deny by default|Explicit endpoint, operation, approved proxy, certificate validation, egress classification and size limits. Recheck redirects.|
|Remote → desktop|Untrusted frames|Authenticate transport, scope URIs, validate schema and freshness, render as data. No automatic local command dispatch.|
|Management → endpoint|Only enrolled, signed directives|May constrain settings and approved artifacts. No unrestricted commands or implicit source retrieval.|

Host creates grants for authenticated principals, never accepts a self-asserted origin. Bind mutable actions to normalized arguments, resource handles and current target identity. Check at decision and use. Children inherit at most the intersection of caller, workspace, machine and tool permissions. Review elevated effects in host-owned UI. Invalidate grants on close, identity change, config widening, expiry, cancellation or revocation. Serialize revocation with admission. Already transmitted data cannot be recalled.

## Platform feasibility, reviewed 2026-12-19

|Platform|Candidate mechanism and evidence|Proof still required|
|---|---|---|
|Windows|[AppContainer](https://learn.microsoft.com/en-us/windows/win32/secauthz/appcontainer-isolation) identity and restricted ACL/capability set for files and networking. [Job Objects](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects) for tree accounting and termination.|Validate child inheritance, actual allowed ACLs, handles, app compatibility, network and descendant coverage. A job alone does not limit file authority.|
|Linux|Private mount and network namespaces where available, least privilege, [Landlock](https://docs.kernel.org/userspace-api/landlock.html) based on supported ABI, [seccomp](https://docs.kernel.org/userspace-api/seccomp_filter.html) to reduce kernel surface, resource controller for quotas.|Check kernel and administrator configuration. Port-level restrictions do not identify a service. Already-open descriptors and shared IPC require separate control. No reliance on syscall filters alone.|
|macOS|Signed purpose-built helper with [App Sandbox](https://developer.apple.com/documentation/security/app-sandbox), minimal [entitlements](https://developer.apple.com/library/archive/documentation/Miscellaneous/Reference/EntitlementKeyReference/Chapters/EnablingAppSandbox.html), private container and narrow broker IPC.|Validate signing and distribution, child inheritance, executable/JIT compatibility, access to user-selected files and cancellation. Arbitrary CLI confinement remains unproven.|

Process profiles declare required guarantees. At launch establish restrictive working directory, explicit argv and environment, no ambient secrets or unnecessary inherited handles, resource and output limits and authorized IPC. Match actual OS controls to that profile. Fail closed for untrusted managed execution where controls are unavailable. A trusted developer may explicitly run an ordinary local shell with disclosed user-level rights where policy permits. Never downgrade a constrained agent or extension to that profile. For tools with broad filesystem rights disclose the access scope before launch. Broker rules alone do not intercept direct OS calls.

Credentials live behind platform vault handles (Windows Credential Manager, macOS Keychain or Linux Secret Service where available). Prefer brokered requests over passing tokens to children. No credentials in argv, project configuration or ordinary logs. Deny operations needing an unavailable vault. Require independent review per execution profile before enabling it.
