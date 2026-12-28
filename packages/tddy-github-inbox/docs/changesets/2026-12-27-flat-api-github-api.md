# 2026-12-27 — The inbox reads GitHub's values from the interface

**Type:** Refactor

- The crate's GitHub `use` paths moved from `tddy_github` to `tddy_github_api::api`, the new
  interface crate `tddy-github/api`; its BUILD deps name `//packages/tddy-github/api` instead of
  `tddy-github`. The values, traits and pure parsers (`ConditionalRead`, `parse_check_runs`,
  `parse_commits`, `RepoSlug`, `GithubStack`) are unchanged, and `tddy-github` still re-exports
  every path.
- Row `P180` (`tddy-github-inbox → tddy-github`) is cut from the flat-dependency allowlist.
- No behaviour change: the acceptance suites kept their assertions and stayed green.

Node n7 of `#flat-api` (#1462).
