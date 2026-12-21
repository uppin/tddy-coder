# 2026-12-20 — Passphrase notices name the vault and the daemon

**Type:** Feature

`passphrase_notices.rs` texts the notice by kind: a vault prompt waits for "your credential
vault passphrase on <daemon>", and the 🔐 item names the session. Covered by the inbox
`passphrase_notices_acceptance` suite, extended with the vault kind.

Cross-package scope: [`2026-12-20-vault-prompt-unlock-gate.md`](../../../../docs/dev/changesets/2026-12-20-vault-prompt-unlock-gate.md).
