# 2026-12-27 — The GitHub PR MCP helpers moved here from tddy-github

**Type:** Refactor

- `github_pr.rs` — the `github_create_pull_request` / `github_update_pull_request` MCP helpers and
  the `MockGithubTransport` recorder — moved from `tddy-github` into this crate (`src/github_pr.rs`,
  with `tests/github_pr_acceptance.rs`), its only user since `tddy-workflow-recipes`' facades went.
  The bodies are unchanged statement for statement; the module now names
  `tddy_github_api::api::github_rest_common`'s constants, this crate's new interface dependency.
  `tddy-github`'s `git_plumbing_shape` test now asserts this crate publishes the module.
- The `MockGithubTransport` dead-code finding (a test double compiled into production, referenced
  only by the moved test) moved with it — its record now lives in this package's
  `docs/code-issues/`.
- No behaviour change: the acceptance suite kept its assertions and stayed green.

Node n7 of `#flat-api` (#1462).
