# 2026-12-09 — A session's pending passphrase as an inbox item

**Type:** Feature

`#key-unlock` node 2 (PR #1188). See [the cross-package entry](../../../../docs/dev/changesets/2026-12-09-key-unlock-prompt-inbox.md).

`sessionNotificationRegistry.recordPassphraseNotice` / `pendingPassphrase` fold a
`PENDING_PASSPHRASE` notification into the session's pending prompt (issued sets it, a resolution
clears it); `useSessionNotifications` routes the source in. `PendingPassphraseItem` — the drawer
row's attention item and the session view's banner — offers "Unlock key" when the operator's own
prompt feed carries the prompt, opens `HostPassphraseDialog` bound to that prompt id on the host
that raised it (a peer daemon included), reads "another operator's key" otherwise, and surfaces a
host refusal instead of flickering to "another operator's" while a refusal is on its way back.
