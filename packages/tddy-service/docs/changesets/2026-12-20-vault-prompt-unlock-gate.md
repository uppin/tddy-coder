# 2026-12-20 — Vault prompt values on the wire

**Type:** Feature

`host.proto`: `HOST_PROMPT_KIND_VAULT_PASSPHRASE = 4`,
`HOST_PROMPT_OPERATION_VAULT_SESSION_START = 8` (7 is `TARGET_CONNECTION`).
`activity.proto`: `PASSPHRASE_OPERATION_VAULT_SESSION_START = 8` with a new `PassphraseKind`
enum (field 6) — activity cannot import host. `session.proto`: `STEP_VAULT_UNLOCK = 8`.

Cross-package scope: [`2026-12-20-vault-prompt-unlock-gate.md`](../../../../docs/dev/changesets/2026-12-20-vault-prompt-unlock-gate.md).
