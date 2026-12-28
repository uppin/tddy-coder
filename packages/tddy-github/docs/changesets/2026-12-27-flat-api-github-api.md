# 2026-12-27 — The crate's values became an interface, and the session token a library

**Type:** Refactor

- Added `api/` — the `tddy_github_api` interface crate: the pull-request values and traits
  (`GithubPrApi`, `GithubPrInsightApi`, `PrRef`, `PrState`, `PrView`, `PrDetail`, `PrLookupOutcome`,
  the check-run, review and comment values), the registered-stack values (`GithubStack`,
  `GithubStackApi`), the conditional-read and trunk-feed values and traits, the OAuth provider and
  device-login types, the login-admission seam (`LoginAdmission`), and the REST constants with the
  pure parsers. The implementation (`src/`) depends on it and re-exports it at the crate root and at
  every old module path; the REST client, the `gh` calls and the auth service stay here.
- Added `session-token/` — the `tddy_github_session_token` library: the `v2` token format, signer,
  verifier, claims, lifetimes and principals, stateless with no I/O, re-exported at the crate root
  and at `session_token_v2`. Within it, `lib.rs` is the module root over `claims.rs`, `key.rs`,
  `error.rs`, `authority.rs`, `signer.rs` and `verifier.rs`.
- Moved out: the GitHub PR MCP helpers (`github_pr.rs` with `tests/github_pr_acceptance.rs`) to
  `tddy-tools`, their only user, and the trunk polling rule `TrunkPoller` (with
  `tests/trunk_feed.rs`) to `tddy-session-activity`'s `trunk_watch.rs`. The interface keeps
  `TrunkFeed` and its values; [trunk-feed.md](../trunk-feed.md) points at the poller's new home.
  `tddy-workflow-recipes`' one-line facades are gone, and `git_plumbing_shape` now asserts which
  crate publishes the moved modules.
- Eleven callers that needed only those surfaces switched to the interface or the session-token
  library; the flat-dependency guard is green with their rows deleted. No behaviour change: every
  test kept its assertions, changing only `use` paths and target ownership.
- The interface's `pr_api.rs` (313 lines) took the values and traits out of the implementation
  `src/pr_api.rs`; that file is better but still over budget (≈ 651 production lines, production
  code resuming after its test modules) — its [code-issue record](../code-issues/oversized-file-pr-api.md)
  is narrowed, not closed.
