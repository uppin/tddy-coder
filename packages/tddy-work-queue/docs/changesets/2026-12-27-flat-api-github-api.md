# 2026-12-27 — The crate reads GitHub's values from the interface

**Type:** Refactor

- The crate's GitHub `use` paths (`assess.rs`, `lineage.rs`, `pr_insight.rs`, the inbox and
  chain-health reads, the stack-sync item ops) moved from `tddy_github` to `tddy_github_api::api`,
  the new interface crate `tddy-github/api`; its BUILD deps name `//packages/tddy-github/api`
  instead of `tddy-github`. The values, traits and pure parsers are unchanged, and `tddy-github`
  still re-exports every path.
- Row `P393` (`tddy-work-queue → tddy-github`) is cut from the flat-dependency allowlist.
- No behaviour change: the acceptance suites kept their assertions and stayed green.

Node n7 of `#flat-api` (#1462).
