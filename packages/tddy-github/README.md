# tddy-github

Everything that talks to GitHub: the OAuth provider and session tokens, and the REST client for
pull requests.

## Module layout

### Identity

| Module | Owns |
|---|---|
| `provider.rs`, `real.rs`, `stub.rs` | the `GitHubOAuthProvider` trait, its live implementation and the test stub |
| `auth_service.rs` | the gRPC `AuthService` implementation over `tddy_service::proto::auth` |
| `session_token_v2.rs` | the `v2` session-token format — Ed25519 over a payload naming its signer's key id: `SessionTokenSigner`, `SessionTokenVerifier`, `SessionTokenAuthority`, `KeyId`, `SessionClaims`, token kinds and TTLs. See [docs/session-token.md](docs/session-token.md) |

### Pull requests

| Module | Owns |
|---|---|
| `github_rest_common.rs` | shared REST constants (`Accept`, API version, user agents) and the token-taking `curl_github_*_with_token` entry points (the API root is a parameter) — a pure leaf; nothing reads a token from the environment |
| `github_pr.rs` | the PR helpers `tddy-tools` exposes over MCP |
| `pr_api.rs` | the `GithubPrApi` / `GithubPrInsightApi` traits and their DTOs — `PrState`, `PrDetail`, `PrFile`, `PrReview`, `CheckRun`, `PrLookupOutcome`, … — plus the live REST implementation |
| `stacks.rs` | the registered PR stacks (`gh stack link`), read over REST (`GET repos/{o}/{r}/stacks/{n}`, `GET …/stacks?pull_request={n}`): `GithubStack` (pulls bottom first), `StackPull`, the `GithubStackApi` trait and `parse_stack` / `parse_stack_list`. Distinct from `gh_stack`, which reads the host's local `gh stack` tracking |
| `pr_json.rs`, `check_runs.rs` | parsing of GitHub's PR, review, comment and check-run JSON, shared by `pr_api` and the GitHub inbox |
| `conditional.rs` | `ConditionalRead` — a `GET` answering `304`/`2xx` with ETag, poll interval and rate-limit headers, over REST (`RestConditionalRead`) or `gh api -i` (`GhCliConditionalRead`). See [docs/conditional-read.md](docs/conditional-read.md) |
| `trunk_feed.rs` | `TrunkFeed` / `TrunkPoller`, the trunk watch's polling rule. See [docs/trunk-feed.md](docs/trunk-feed.md) |

These three arrived from `tddy-workflow-recipes`, where 2,124 lines of GitHub REST sat inside a
crate about workflow recipes while the crate named after the service had no PR surface at all.
`tddy-workflow-recipes` keeps one-line `pub use` facades for `github_rest_common` and `github_pr`, so
`tddy_workflow_recipes::github_pr::…` still resolves. Write new code against `tddy_github` directly.
The client's acceptance suites live here (`tests/github_pr_acceptance.rs`,
`github_qualified_head_acceptance.rs`, `pr_status_view_acceptance.rs`).

## Dependency rules

`tddy-github` depends on `tddy-rpc`, `tddy-service` (for the generated `proto::auth` types) and
`tddy-core`.

**The `tddy-core` edge exists for one reason**: `pr_api`'s public trait methods return
`Result<_, tddy_core::WorkflowError>`, in 16 production signatures. It closes no cycle — `tddy-core`
depends on none of `tddy-github`, `tddy-service` or `tddy-workflow-recipes`.

**`tddy-github` must never depend on `tddy-workflow-recipes`.** That crate holds the facades pointing
here, so an edge back would make the pair mutually dependent.
`tests/git_plumbing_shape.rs` asserts this.

> The same facade edge already forced one change elsewhere: `tddy-service` depended on
> `tddy-workflow-recipes`, which with `recipes → github → service` became a package cycle. Since
> `tddy-service`'s only use of recipes is inside a `#[cfg(test)]` module, that dependency is now a
> **dev-dependency** — Cargo permits cycles through those.

## Documentation

- [docs/rest-token.md](docs/rest-token.md) — how a REST call gets its token; no environment read
- [docs/conditional-read.md](docs/conditional-read.md) — conditional reads under the GitHub inbox; [docs/trunk-feed.md](docs/trunk-feed.md) — the trunk poller
- [docs/device-flow.md](docs/device-flow.md), [docs/session-token.md](docs/session-token.md)
- [docs/changesets/](docs/changesets/) — change history; [docs/code-issues/](docs/code-issues/) — open findings
