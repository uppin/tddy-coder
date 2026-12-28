# tddy-github

Everything that talks to GitHub: the OAuth provider and session tokens, and the REST client for
pull requests.

## Module layout

The crate is three pieces: an **interface** (`api/`, built as the `tddy_github_api` crate), a
**session-token library** beside it (`session-token/`, the `tddy_github_session_token` crate), and
the **implementation** (`src/`), which depends on both and re-exports them at the crate root and at
every old module path. Callers that need only values, traits and pure parsers depend on the
interface; the REST client, the `gh` calls and the auth service stay here.

### Interface — `api/` (`tddy_github_api`)

| Module | Owns |
|---|---|
| `pr_api.rs` | the `GithubPrApi` / `GithubPrInsightApi` traits and their values — `PrRef`, `PrState`, `PrView`, `PrDetail`, `PrFile`, `CheckRun`, `PrLookupOutcome`, the search values — and the pure parsers `qualified_head` / `owner_repo_from_remote_url`. The live REST client stays in the implementation |
| `stacks.rs` | the registered PR stacks (`gh stack link`) as values: `GithubStack` (pulls bottom first), `StackPull`, the `GithubStackApi` trait and the pure parsers. Distinct from `gh_stack`, which reads the host's local `gh stack` tracking |
| `pr_json.rs`, `check_runs.rs` | pure parsing of GitHub's PR, review, comment and check-run JSON into the interface's values, shared by the implementation and the GitHub inbox |
| `conditional.rs` | `ConditionalRead` — a `GET` answering `304`/`2xx` with ETag, poll interval and rate-limit headers — as a trait and values; the REST and `gh api -i` transports stay in the implementation. See [docs/conditional-read.md](docs/conditional-read.md) |
| `trunk_feed.rs` | the trunk watch's reading half: `TrunkFeed`, `TrunkCommit`, `RepoSlug`, `Conditional`, `GhApi`, the REST constants and the pure parsers. The polling rule (`TrunkPoller`) lives with its only user, `tddy-session-activity` |
| `provider.rs` | the `GitHubOAuthProvider` trait, the device-login types (`DeviceLoginStart`, `DeviceLoginPoll`) and the login-admission seam's types |
| `auth_service.rs` | `LoginAdmission` — what a daemon is asked about every completed GitHub sign-in |
| `github_rest_common.rs` | the REST constants every caller names (`Accept`, API version, user agents, API root) |

### Session token — `session-token/` (`tddy_github_session_token`)

A library, not an interface: stateless crypto and claims with no I/O, re-exported by this crate at
`session_token_v2` and the crate root. `lib.rs` is the module root; the format lives in `claims.rs`
(values and TTLs), `key.rs` (`KeyId`, SPKI), `error.rs`, `authority.rs` (`SessionTokenAuthority`),
`signer.rs` and `verifier.rs`. See [docs/session-token.md](docs/session-token.md).

### Implementation — `src/`

| Module | Owns |
|---|---|
| `provider.rs`, `real.rs`, `stub.rs` | the live OAuth provider and the in-memory stub behind the interface's trait |
| `auth_service.rs` | the gRPC `AuthService` implementation over `tddy_service::proto::auth` |
| `github_rest_common.rs` | the token-taking `curl_github_*_with_token` entry points (the API root is a parameter) — a pure leaf; nothing reads a token from the environment |
| `pr_api.rs` | the live REST implementation of the two PR traits (`RealGithubPrApi`) and its JSON helpers |
| `stacks.rs`, `pr_json.rs`, `check_runs.rs`, `conditional.rs`, `trunk_feed.rs` | the transports and clients behind the interface's traits |
| `session_token_v2.rs` | a re-export of the session-token library, kept for existing paths |
| `gh_stack.rs`, `user_api.rs` | the host's local `gh stack` tracking; the user REST API |

The PR helpers `tddy-tools` exposes over MCP moved to their only user (`tddy-tools/src/github_pr.rs`
with `tests/github_pr_acceptance.rs`); the trunk poller moved to `tddy-session-activity`
(`trunk_watch.rs`, with `tests/trunk_feed.rs`). `tddy-workflow-recipes` names the interface directly
(`tddy_github_api::api::…`) for its merge-pr REST calls. Write new code against `tddy_github` — the
crate root re-exports the whole interface.

## Dependency rules

`tddy-github` depends on `tddy-rpc`, `tddy-service` (for the generated `proto::auth` types) and
`tddy-core`.

**The `tddy-core` edge exists for one reason**: the PR traits' error is the workflow error, in 16
production signatures. It closes no cycle — `tddy-core` depends on none of `tddy-github`,
`tddy-service` or `tddy-workflow-recipes`.

**`tddy-github` must never depend on `tddy-workflow-recipes`.** That crate once held facades pointing
here, so an edge back would have made the pair mutually dependent; the facades are gone and its
callers name the interface directly. `tests/git_plumbing_shape.rs` asserts which crate publishes the
PR helpers and that the interface stays published from here.

> The same facade edge already forced one change elsewhere: `tddy-service` depended on
> `tddy-workflow-recipes`, which with `recipes → github → service` became a package cycle. Since
> `tddy-service`'s only use of recipes is inside a `#[cfg(test)]` module, that dependency is now a
> **dev-dependency** — Cargo permits cycles through those.

## Documentation

- [docs/rest-token.md](docs/rest-token.md) — how a REST call gets its token; no environment read
- [docs/conditional-read.md](docs/conditional-read.md) — conditional reads under the GitHub inbox; [docs/trunk-feed.md](docs/trunk-feed.md) — the trunk feed and the poller
- [docs/device-flow.md](docs/device-flow.md), [docs/session-token.md](docs/session-token.md)
- [docs/changesets/](docs/changesets/) — change history; [docs/code-issues/](docs/code-issues/) — open findings
