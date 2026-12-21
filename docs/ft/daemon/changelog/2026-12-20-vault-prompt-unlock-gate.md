# 2026-12-20 — A start asks for a locked vault's passphrase, and waits

A session start that needs the operator's credential vault no longer fails on a locked one: the
start raises a vault passphrase prompt for the session's owner and waits, reporting a
`vault_unlock` step naming the daemon. The answer opens the vault without an unlock slot and
counts against the same per-login backoff as `UnlockVault`. Three wrong answers, a cancel, a
decline, an expiry, or no vault at all refuse the start, naming the vault and the daemon. The
prompt shows where the SSH key prompt does — the start form's dialog, or the orchestrating
session's inbox ("Unlock vault") and a Desktop notification for a start an agent tool made.

Full scope (seventeen packages): [`2026-12-20-vault-prompt-unlock-gate.md`](../../../dev/changesets/2026-12-20-vault-prompt-unlock-gate.md).
Permanent docs: [session-auth.md](../session-auth.md) (the start's vault gate),
[session-notifications.md](../session-notifications.md) (the "Unlock vault" item),
[provider-accounts.md](../provider-accounts.md) (the start default),
[create-session-package.md](../../web/create-session-package.md) (the form dialog), and
[tddy-desktop-tauri.md](../../desktop/tddy-desktop-tauri.md) (the Desktop notification).
