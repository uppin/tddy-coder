# 2026-12-27 — The crate reads GitHub's values from the interface, the token from the library

**Type:** Refactor

- `pull_request_view.rs`'s GitHub `use` paths moved from `tddy_github` to `tddy_github_api::api`
  (the PR values) and its session-token paths to `tddy_github_session_token`, the two new targets
  of `tddy-github`; its BUILD deps and Cargo manifest name them instead of `tddy-github`. The
  values and types are unchanged, and `tddy-github` still re-exports every path.
- Row `P404` (`tddy-worktree-service → tddy-github`) is cut from the flat-dependency allowlist.
- No behaviour change: the acceptance suites kept their assertions and stayed green.

Node n7 of `#flat-api` (#1462).
