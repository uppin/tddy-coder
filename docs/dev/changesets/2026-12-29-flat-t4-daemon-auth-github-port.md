# 2026-12-29 — Daemon-auth takes the GitHub providers through a port in `tddy-github/api`

**Type:** Refactor

PR #1581 (`#flat-t4` 16) cuts the allowlist row `P103` (`tddy-daemon-auth` →
`tddy-github`) without a behaviour change.

- `tddy-github/api` (`api/auth_port.rs`) gains the `GitHubAuthPort` port and the
  `GitHubProviderChoice` value, and re-exports the session-token values daemon-auth
  names (`GitHubUser`, `SessionTokenSigner`, `TokenKind`, `TokenPrincipal`,
  `GITHUB_PROVIDER` and the token lifetimes). `RealGitHubAuthPort` in `tddy-github`
  (`src/auth_port.rs`) implements the port: it builds the real and stub providers
  and wraps one in `AuthServiceImpl`'s `auth.AuthService` entry.
- `tddy-daemon-auth` depends on `//packages/tddy-github/api` only. Its builders take
  the port, and `tddy-daemon` wiring injects `RealGitHubAuthPort`.
- The sign-in RPC suites that need the real provider run in
  `tddy-daemon-auth/whole/wiring-tests`; the resolver and storage suites inject a
  test double for the port.

## Decisions

- The port sits in `tddy-github/api` (the owner's interface). Rejected: a port in
  daemon-auth's own api — the providers are GitHub's to describe.
- The `RpcService` test doubles in `tddy-daemon-auth` (`src/test_port.rs` and the
  `NoService` doubles in the storage-posture and vault-lifetime suites) carry
  `#[async_trait]`, matching the `#[async_trait]` trait they implement.
- `tddy-worktree-service/whole/wiring-tests` depends on `tddy-github`, because its
  `remote_git_livekit_support` names `tddy_github::RealGitHubAuthPort` directly.

Durable reference: [`auth-service.md`](../../../packages/tddy-daemon-auth/docs/auth-service.md),
[`device-flow.md`](../../../packages/tddy-github/docs/device-flow.md),
[`flat-dependencies.md`](../guides/flat-dependencies.md).
