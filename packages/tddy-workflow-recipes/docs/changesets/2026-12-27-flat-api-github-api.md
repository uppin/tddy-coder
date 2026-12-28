# 2026-12-27 — The crate names the GitHub interface directly, and its facades are gone

**Type:** Refactor

- `merge_pr`'s REST merge now names `tddy_github_api::api::github_rest_common` directly, the new
  interface crate `tddy-github/api`; its BUILD deps and Cargo manifest name
  `//packages/tddy-github/api` instead of `tddy-github`.
- `src/github_pr.rs` and `src/github_rest_common.rs` are deleted — they were one-line re-exports of
  `tddy-github`. `github_pr.rs` itself moved on to its only user, `tddy-tools`, with its
  `github_pr_acceptance` suite; `tddy_workflow_recipes::github_pr::…` no longer resolves, and new
  code names the interface.
- Row `P401` (`tddy-workflow-recipes → tddy-github`) is cut from the flat-dependency allowlist.
- No behaviour change: the acceptance suites kept their assertions and stayed green.

Node n7 of `#flat-api` (#1462).
