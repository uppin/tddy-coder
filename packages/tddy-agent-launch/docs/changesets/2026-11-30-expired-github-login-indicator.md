# 2026-11-30 — Rejected tokens are refused; sign-in-less sessions are told to sign in

**Type:** Fix

`SessionAccountAccess` records a 401 against the vault owner
(`report_github_rejection`), and `acting_token` refuses with
`SessionIdentityRefusal::GithubRejected(problem)` — naming GitHub's 401 and "sign in again in
Tddy" — while a rejection stands (commit paths unchanged). `vault_store` returns `NoSignIn`
when vaults are wired but the session holds no sign-in; `default_provider_account` treats it
like `NoVaultsConfigured` (`Ok(None)`). Both map to `unauthenticated` in `status_of_refusal`.

Cross-package: [the changeset entry](../../../docs/dev/changesets/2026-11-30-expired-github-login-indicator.md).
