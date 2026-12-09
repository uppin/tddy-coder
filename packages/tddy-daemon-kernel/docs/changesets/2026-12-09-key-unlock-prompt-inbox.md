# 2026-12-09 — The pending-passphrase notification source and notice

**Type:** Feature

`#key-unlock` node 2 (PR #1188). See [the cross-package entry](../../../../docs/dev/changesets/2026-12-09-key-unlock-prompt-inbox.md).

`SessionNotificationSource::PendingPassphrase`, `PassphraseNotice` (`daemon_instance_id`,
`prompt_id`, `operation`, `expires_at_unix_ms`, `resolved`) and `SessionNotification.passphrase`,
with `tddy_ssh_key::KeyOperation` re-exported for the notice's readers; the field rolled out to
every full-field literal (55 in 7 crates). Gains a `tddy-ssh-key` dependency for it.
