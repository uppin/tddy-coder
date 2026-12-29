# 2026-12-28 — A run reaches its specialized agents through injected ports

**Type:** Refactor

- `run_main` takes a `SpecializedAgentPorts` parameter: the `AgentDefSource` a run resolves its
  specialized-agent defs from, and the `SpecializedBackendFactory` that builds a resolved def's
  workflow backend. Both binaries wire it (`tddy-coder-cli`, `tddy-demo`); the run itself names
  neither, so the crate's production edge to `tddy-discovery`'s implementation is gone
  (allowlist row `P78`) and it edges the `:api` alone.
- The backend factory is the crate's own port: a def's credential header and model id reach the
  provider exactly as before, asserted now by the backend's own tests, which own them.
- No behaviour change: every suite kept its assertions; the backend tests use a recording factory
  handing out a def-echoing backend at the port seam.

Node p14 of `#flat-ports` (#1486).
