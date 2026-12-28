# 2026-12-27 — The kernel reads the session token from its new library

**Type:** Refactor

- `local_token_tonic_adapter.rs`'s session-token `use` paths moved from `tddy_github` to
  `tddy_github_session_token`, the new library part `tddy-github/session-token`; its BUILD deps and
  Cargo manifest name `//packages/tddy-github/session-token` instead of `tddy-github`. The types
  and their shapes are unchanged, and `tddy-github` still re-exports every path.
- Row `P108` (`tddy-daemon-kernel → tddy-github`) is cut from the flat-dependency allowlist.
- No behaviour change: the suite kept its assertions and stayed green.

Node n7 of `#flat-api` (#1462).
