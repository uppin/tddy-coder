# 2026-12-28 — The permission-answer surfaces reach discovery through its api

**Type:** Refactor

- The crate now depends on `tddy-discovery`'s `:api` (`tddy_discovery_api`) instead of its
  implementation: the permission-answer and pending-question surfaces
  (`answers`, `pending_answers`, `service/question_answers`) name the discovery vocabulary —
  permission request views and answers, `SubagentSession`, `PromptOutcome` — and read it through
  the interface; the turn loops and the registry are not named here.
- Allowlist row `P250` (`tddy-session-activity → tddy-discovery`) is cut with its `MAY_STAY`
  line; the guard is green without it.
- Tests changed only their `use` paths; every suite kept its assertions and stayed green.

Node p6 of `#flat-ports` (#1476).
