# 2026-12-09 — PassphraseNoticePublisher: a session's prompt on the bus

**Type:** Feature

`#key-unlock` node 2 (PR #1188). See [the cross-package entry](../../../../docs/dev/changesets/2026-12-09-key-unlock-prompt-inbox.md).

`passphrase_notices::PassphraseNoticePublisher` implements the host prompt registry's
`PromptLifecycleSink`: a prompt issued with a session context becomes a `PENDING_PASSPHRASE`
notification, `ATTENTION_REQUIRED`, for the session's OS user, labelled the way the drawer labels;
its resolution is published as `ACTIVITY` with `resolved`. The notification names the prompt, its
host and the operation, never the key path. The publisher owns expiry timing — it sleeps to
`expires_at_unix_ms` and announces the resolution then, deduped against the registry's own
announcement by a `resolved` flag. A prompt of no session publishes nothing.
