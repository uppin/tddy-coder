# 2026-12-20 — The vault gate a start settles before it reads anything

**Type:** Feature

`vault_gate.rs` carries the gate: `VaultPassphraseAsker`, `VaultPassphraseRequest` /
`VaultPromptAbout` / `VaultOperation::SessionStart`, `VaultPrompting::{FailFast, AskOperator}`,
and `settle_vault` — open passes at once, uninitialized refuses without a prompt, locked asks up
to `MAX_VAULT_PASSPHRASE_TRIES = 3` through the shared throttle, every refusal a `VaultRefusal`
naming the vault and the daemon. No secrets reach the refusal texts.

Cross-package scope: [`2026-12-20-vault-prompt-unlock-gate.md`](../../../../docs/dev/changesets/2026-12-20-vault-prompt-unlock-gate.md).
