# 2026-12-10 — The `ssh-key` toolcall verb: an agent's git asks its session's host to unlock the key

**Type:** Feature
**PR:** [#1191](https://github.com/uppin/tddy-coder/pull/1191) (`#key-unlock` 4/7)

Added the `ssh-key` verb beside `github-token` on the toolcall protocol: `SshKeyRequest { host,
options }` names only where ssh is going; `SshKeyResponse` says only whether ssh may run (`Ready`,
`Refused { reason }`, `Expired`, `Cancelled`) — no variant carries a secret, and the wire shape is
pinned by a unit test. `request_ssh_key(socket, request)` sends it over `dispatch_toolcall` and maps
a missing socket, a transport failure or an unrecognised answer to a readable `Refused`. The
listener dispatches `SshKey` to the per-instance `ListenerHandlers.ssh_key` when one is bound, and
refuses the verb when there is none — no environment fallback, the same rule `github-token` follows.
