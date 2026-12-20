# PRD — A session start asks for a locked vault's passphrase, and waits

**Date**: 2026-12-20
**PRD Type**: Enhancement
**Streak**: `#vault-prompt` 3/5 (stack `loopback-secret-transport`, position 3)

## Affected features

- [session-auth.md](../session-auth.md) — a vault can be opened from a prompt; the wrong-passphrase
  backoff is shared
- [session-notifications.md](../session-notifications.md) — the pending passphrase item covers a vault
- [provider-accounts.md](../provider-accounts.md), [account-linking.md](../account-linking.md) — a start
  that resolves an account no longer fails on a locked vault
- [../web/create-session-package.md](../../web/create-session-package.md) — the start form's dialog
- [../desktop/tddy-desktop-tauri.md](../../desktop/tddy-desktop-tauri.md) — native notification

## Summary

A session start that needs the operator's credential vault — its account identity, its provider
route, a Coder target's credentials — fails with "the signed-in person's credential vault is locked
on this daemon" when that daemon has not opened it since it started or since it closed it idle. On a
peer reached through this daemon, the operator then has to open that peer's own dashboard and sign in
there. This node makes the start **ask instead**, the same way it asks for a locked SSH key.

## Proposed changes

- Before a start resolves anything from the vault, the daemon that owns the vault checks it. A
  **locked** vault raises a **vault passphrase prompt** for the session's owner, and the start waits,
  reporting a `vault_unlock` start step naming the daemon.
- The prompt belongs to the operator's GitHub user — which is also whose vault it is — and is shown
  where the SSH key prompt is: the start form's dialog; for a start an agent tool made, the
  orchestrating session's inbox ("Unlock vault") and a Desktop notification. Telegram declines it.
- The answer opens the vault **without** handing out an unlock slot: it stays open until it goes
  unused for `github.open_vault_idle_ttl_seconds` or the daemon restarts, and the next start after
  that asks again.
- **Wrong passphrase**: asked again, saying so, up to three times; the third failure fails the start
  naming the vault and the daemon. Wrong answers count against the same per-login backoff as
  `UnlockVault`, so the prompt is not a second, unthrottled guessing path.
- **Cancel, decline or no answer**: the start stops at once (cancel, decline) or when the prompt
  expires — two minutes, never later than 30 s before the start's own deadline — naming the vault,
  the daemon and how to retry. The prompt is withdrawn.
- **No vault yet** (never created on that daemon): no prompt; the start fails as today, saying how to
  create it.
- The passphrase exists decrypted only in the daemon that owns the vault, between the answer and the
  key derivation; it is never logged, never in a response, never stored in session state.
- A start forwarded to a peer raises the prompt on the peer, whose vault it is.

## Acceptance criteria

- [ ] A start on a daemon whose vault is locked raises one vault prompt for its owner and reports `vault_unlock`
- [ ] The right passphrase opens the vault without an unlock slot and the start completes
- [ ] A wrong passphrase is asked again saying so; the third fails the start naming the vault and daemon
- [ ] Wrong answers through the prompt and through `UnlockVault` share one backoff
- [ ] Cancel or decline ends the start at once and withdraws the prompt; no answer fails it before the start's deadline
- [ ] An uninitialized vault fails the start without a prompt
- [ ] A start an agent tool made puts the prompt in the orchestrator's inbox and on the Desktop
- [ ] The start form and the inbox show "Unlock vault" with the daemon's name, answered through the store
- [ ] No passphrase appears in any log, error, response or session record
