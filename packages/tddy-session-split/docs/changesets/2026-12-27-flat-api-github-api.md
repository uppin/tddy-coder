# 2026-12-27 — The crate reads the session token from its new library

**Type:** Refactor

- `agent_credentials.rs`'s session-token `use` paths moved from `tddy_github` to
  `tddy_github_session_token`, the new library part `tddy-github/session-token`; its BUILD deps and
  Cargo manifest name `//packages/tddy-github/session-token` instead of `tddy-github`. The types
  and their shapes are unchanged, and `tddy-github` still re-exports every path.
- Row `P325` (`tddy-session-split → tddy-github`) is cut from the flat-dependency allowlist.
- No behaviour change: the acceptance suites kept their assertions and stayed green.

Node n7 of `#flat-api` (#1462).
