# 2026-12-28 — The agent allowlist mapping is the kernel's own

**Type:** Refactor

- `agent_list_mapping` moved into this crate from `tddy-discovery` (#flat-ports 6/16): the
  mapping is the daemon's own ListAgents vocabulary — its config entries and its model
  registry's assistants — so the kernel that owns both no longer reaches into the discovery
  implementation for it. The module doc in `daemon-kernel.md` and the catalog service doc in
  `tddy-discovery` say where it stands now; `tddy-session-lifecycle` still re-exports it at the
  old `tddy_session_lifecycle::agent_list_mapping` path.
- Allowlist row `P107` (`tddy-daemon-kernel → tddy-discovery`) is cut with its `MAY_STAY` line;
  the guard is green without it.

Node p6 of `#flat-ports` (#1476).
