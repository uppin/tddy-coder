# 2026-12-09 — The generated passphrase notice on the client

**Type:** Feature

`#key-unlock` node 2 (PR #1188). See [the cross-package entry](../../../../docs/dev/changesets/2026-12-09-key-unlock-prompt-inbox.md).

Regenerated: `HostPromptEvent.session_id`/`operation` with `HostPromptOperation`, and
`SessionNotificationEvent.passphrase` with `PassphraseNotice`/`PassphraseOperation` — the types the
dialog, the inbox item and the notification feed read.
