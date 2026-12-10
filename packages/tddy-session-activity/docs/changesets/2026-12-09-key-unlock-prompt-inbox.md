# 2026-12-09 — The pending passphrase on the wire, and no watch matches it yet

**Type:** Feature

`#key-unlock` node 2 (PR #1188). See [the cross-package entry](../../../../docs/dev/changesets/2026-12-09-key-unlock-prompt-inbox.md).

`session_notification_event` maps `SessionNotificationSource::PendingPassphrase` and its
`PassphraseNotice` field-for-field into the proto (the local `PassphraseOperation` mirror). The
session-watch matcher matches nothing for the source: which watch a session waiting on its key
wakes is `#key-unlock` 7/7's decision. The new literal rolled out to every full-field constructor.
