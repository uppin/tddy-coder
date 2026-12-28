# 2026-12-28 — The spawn argv reaches discovery through its api

**Type:** Refactor

- The crate now depends on `tddy-discovery`'s `:api` (`tddy_discovery_api`) instead of its
  implementation: `agent_argv` and `split_session` name the discovery vocabulary — the
  agent and harness-profile definitions and the roster seed they hand a spawned agent — and
  read it through the interface.
- The roster seed codec now lives in `tddy-discovery`'s `library` part
  `tddy-discovery-roster-seed`, generic over `prost::Message`; the `SessionAgentRoster`
  spelling and the env reader stay in `tddy-discovery`, re-exported at the old paths.
- Allowlist row `P323` (`tddy-session-split → tddy-discovery`) is cut with its `MAY_STAY`
  line; the guard is green without it.
- Tests changed only their `use` paths; every suite kept its assertions and stayed green.

Node p6 of `#flat-ports` (#1476).
