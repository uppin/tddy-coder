# 2026-11-30 — Vault-token 401s are recorded against the vault owner

**Type:** Fix

Every GitHub call made with a vault token goes through `RecordingGithubClient`
(`work_queue_tools.rs`): a `returned HTTP 401` answer is recorded against the vault owner
(`SessionAccountAccess::report_github_rejection`) and the error returned unchanged. Both
client constructors wrap the vault path — `GithubSource::client` (stack tools) and
`GitEnv::github_client` (git work) — while Local gh projects keep the host's `gh` client
unwrapped. Covered by `a_401_from_a_vault_backed_read_is_recorded_against_the_vault_owner`.
The PR-status refresh path reads through the inbox cache and holds no vault token, so it
records nothing; the next direct call with the dead token does.

Cross-package: [the changeset entry](../../../docs/dev/changesets/2026-11-30-expired-github-login-indicator.md).
