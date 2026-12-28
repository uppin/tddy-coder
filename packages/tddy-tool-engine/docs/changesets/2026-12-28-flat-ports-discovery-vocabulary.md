# 2026-12-28 — The tool windows and answers reach discovery through its api

**Type:** Refactor

- The crate now depends on `tddy-discovery`'s `:api` (`tddy_discovery_api`) instead of its
  implementation: `read_window`, `search_window`, `search_tools` and
  `project_home_answer_tools` name the discovery vocabulary — the turn and window values,
  `SubagentSession`, the answer shapes — and read it through the interface; the turn loops and
  the registry are not named here.
- Allowlist row `P367` (`tddy-tool-engine → tddy-discovery`) is cut with its `MAY_STAY` line;
  the guard is green without it.
- Tests changed only their `use` paths; every suite kept its assertions and stayed green.

Node p6 of `#flat-ports` (#1476).
