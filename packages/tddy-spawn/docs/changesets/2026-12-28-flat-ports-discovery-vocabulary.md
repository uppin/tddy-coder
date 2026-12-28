# 2026-12-28 — The spawn env reaches discovery through its api

**Type:** Refactor

- The crate's tests now depend on `tddy-discovery`'s `:api` (`tddy_discovery_api`) instead of
  its implementation: `agent_def_spawn_argv_unit` names the agent-definition vocabulary and
  reads it through the interface; the turn loops and the registry are not named here.
- Allowlist test row `T38` (`tddy-spawn → tddy-discovery`) is cut with its `MAY_STAY` line;
  the guard is green without it.
- The changed test kept its assertions and stayed green.

Node p6 of `#flat-ports` (#1476).
