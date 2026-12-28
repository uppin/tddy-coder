# tddy-sandbox-rules

Flat-dependency class: `library` — the pure rules of `tddy-sandbox`, split out of the deep module so
the callers that need only them depend on this and never on the implementation.

It holds what needs no I/O and makes no jail decision of its own: the context glob and path
matching, the context manifest and its diff, the link rules, the managed-codebase preamble, the
read-grant baseline, `sha256_hex`, the egress-log path, the session id taken from a lookup, and
`SandboxHandle`, the child-process handle the platform backends wrap their spawned runner in (it
owns the `std::process::Child`, and is a value a backend builds and a caller drives — the deep
module's spawn code stays in `tddy-sandbox`).

`tddy-sandbox` re-exports it (through its `:api` and at its own root), so existing
`tddy_sandbox::…` paths keep working; a caller that may not depend on the implementation takes it
from `tddy-sandbox/api`, which re-exports it too.
