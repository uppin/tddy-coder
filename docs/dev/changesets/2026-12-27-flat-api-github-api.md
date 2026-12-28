# 2026-12-27 — tddy-github gives its pull-request values an `:api`, and the session token a library of its own

**Type:** Refactor

- `tddy-github` gained an interface crate, `tddy-github/api` (`tddy_github_api`): the pull-request
  values and traits (`PrRef`, `PrState`, `PrView`, `PrDetail`, `GithubPrApi`, `GithubPrInsightApi`,
  `PrLookupOutcome`), the registered-stack values (`GithubStack`, `GithubStackApi`), the
  conditional-read and trunk-feed values and traits (`ConditionalRead`, `TrunkFeed`, `RepoSlug`,
  `TrunkCommit`, `Conditional`, `GhApi`, the REST constants and the pure parsers), the OAuth
  provider and device-login types (`GitHubOAuthProvider`, `DeviceLoginStart`, `DeviceLoginPoll`),
  the login-admission seam (`LoginAdmission`), and `RateLimit` / `GithubReadError` /
  `TrunkReadError`. The REST client, the `gh` calls and the auth service stay in the
  implementation, which re-exports the interface at the crate root and at every old module path.
- The session token moved out of `tddy-github` into a library part beside it,
  `tddy-github/session-token` (`tddy_github_session_token`): the `v2` format, signer, verifier,
  claims, lifetimes, `TokenKind`, `TokenPrincipal` and `GitHubUser` — stateless crypto with no
  I/O. `tddy-github` re-exports it at the crate root and at `session_token_v2`. Within the library,
  `lib.rs` is the module root over `claims.rs`, `key.rs`, `error.rs`, `authority.rs`, `signer.rs`
  and `verifier.rs`.
- Eleven crates that needed only those surfaces stopped depending on the implementation:
  `tddy-app-debug`, `tddy-daemon-kernel`, `tddy-github-inbox`, `tddy-session-activity`,
  `tddy-session-agents`, `tddy-session-split`, `tddy-session-tool-client`, `tddy-telegram`,
  `tddy-work-queue`, `tddy-workflow-recipes` and `tddy-worktree-service` now name the interface
  (`tddy_github_api::api::…`) or the session-token library, cutting rows P41, P108, P180, P251,
  P263, P325, P338, P350, P393, P401 and P404 from the flat-dependency allowlist (`MAY_STAY`
  included). Kept for tranche 3: P17, P135, P293, T48, P103, P79, T41.
- Two pieces moved to their only user: the trunk polling rule `TrunkPoller` (with `TrunkChange`,
  `PollOutcome` and its `tests/trunk_feed.rs` suite) into `tddy-session-activity`'s
  `trunk_watch.rs`, and the GitHub PR MCP helpers (`github_pr.rs` with
  `tests/github_pr_acceptance.rs`) into `tddy-tools`. `tddy-workflow-recipes`' one-line facades are
  gone; its `merge_pr` REST merge names the interface directly. The
  `github_rest_call_carries_the_session_hosts_token` test moved into `tddy-github`, which gained
  `tddy-stdio-testing` as a dev dependency for it; `tddy-github`'s `git_plumbing_shape` test now
  asserts which crate publishes the moved modules.
- No behaviour change: every existing test keeps its assertions; a test changed only its `use`
  paths and target ownership. Evidence: the flat-dependency guard green with the eleven rows
  deleted (`//tools/flat-dependencies:guard_test`, `:lines_test`), the touched crates' own scoped
  Bazel suites green, `tddy-github`'s build, tests and lint green after the session-token split.
- Deferred, recorded in the code-issue records: the implementation `pr_api.rs` still carries ≈ 651
  production lines after its values moved to the interface (its record narrowed, not closed), and
  `svc_spawn_split_agent.rs` took +2 line-wrapping lines from the path rewrite.
