# 2026-12-20 — The start settles the vault once, before dispatch

**Type:** Feature

`start_vault_unlock.rs` is the gate's one call in `start_here_body` (the `start_key_unlock`
shape): `StartVaultAsker` bounds the wait (`KEY_PROMPT_MARGIN` before the deadline), ends it at
once on cancel, and reports the `StartStep::VaultUnlock` phase. `start_vault_prompting` waits
`AtStart` for a form start and `MidSession` in the orchestrator's inbox for an agent-tool start.
The rebase onto `master` also named the new step in `start_task_log.rs`.

Cross-package scope: [`2026-12-20-vault-prompt-unlock-gate.md`](../../../../docs/dev/changesets/2026-12-20-vault-prompt-unlock-gate.md).
