# 2026-12-20 — Refuse vault passphrases from off this machine

**Type:** Feature

`UnlockVault` and `ResetVault` call `require_this_machine` before any derivation, throttle turn,
or backoff count: an elsewhere caller is refused `permission_denied`, still locked, backoff
untouched, nothing set aside.

Deferred, not split here: `auth_service/vault.rs` 515 → 526 production lines (already over budget;
every `#vault-prompt` successor touches it — split in a follow-up after the stack lands).

Cross-package scope: [`2026-12-20-vault-prompt-loopback-secret-transport.md`](../../../../docs/dev/changesets/2026-12-20-vault-prompt-loopback-secret-transport.md).
