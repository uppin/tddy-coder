# 2026-12-28 — The ACP update values get an api

**Type:** Refactor

- The crate gains its `:api` (`tddy_agent_backend_api`, built from `api/`): the `AcpUpdate`
  stream values and the tool-call status they carry — what a caller of an ACP conversation reads
  while the turn runs. The driver, its child process and its hooks stay in the implementation,
  which re-exports the interface at the old paths.
- `tddy-discovery`'s new interface depends on this one: `SubagentSession::updates` returns a
  receiver of these values, so a caller of a subagent conversation names them without reaching
  the backend's implementation.

Node p6 of `#flat-ports` (#1476).
