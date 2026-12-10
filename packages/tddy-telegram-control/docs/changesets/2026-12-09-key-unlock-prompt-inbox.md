# 2026-12-09 — A passphrase is never answered from a chat

**Type:** Feature

`#key-unlock` node 2 (PR #1188). See [the cross-package entry](../../../../docs/dev/changesets/2026-12-09-key-unlock-prompt-inbox.md).

The Telegram operator channel declines `SessionNotificationSource::PendingPassphrase`: a passphrase
is answered only where it can be encrypted for the host it was raised on — the web inbox and the
Desktop, never a chat. Telegram may never carry the prompt, so it is not carried at all.
