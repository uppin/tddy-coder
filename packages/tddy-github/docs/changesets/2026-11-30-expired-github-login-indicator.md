# 2026-11-30 — `GetAuthStatus` reports a token GitHub has rejected

**Type:** Fix

`github_rest_common::is_rejected_credential` recognises a `returned HTTP 401` failure.
`get_auth_status` reports `GitHubCredentialState` (`OK`, or `REJECTED` with
`SessionVaults::github_rejection`'s text via the new
`vault::github_rejection_of`); unauthenticated stays `UNSPECIFIED` / `""`.

Cross-package: [the changeset entry](../../../docs/dev/changesets/2026-11-30-expired-github-login-indicator.md).
