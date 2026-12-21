# 2026-12-21 — A running session settles its vault before interactive reads

**Type:** Feature

New `session_vault_settle.rs` (`SessionVaultSettle::mid_session` with the session id in the
prompt, `before_resume`, per-owner coalescing over the daemon's shared throttle).
`SessionGithubCredential::github_token` settles first, then answers from its start-pinned
account — a pin refused because the start met the vault locked re-resolves only after that
settle opens it ([W] fix); every other refusal stays pinned. Resume paths settle before
resolving the account.

Cross-package scope: [`2026-12-21-vault-prompt-mid-session.md`](../../../../docs/dev/changesets/2026-12-21-vault-prompt-mid-session.md).
Permanent docs: [`module-layout.md`](../module-layout.md).
