# 2026-12-09 — The prompt names its session and operation on the wire

**Type:** Feature

`#key-unlock` node 2 (PR #1188). See [the cross-package entry](../../../../docs/dev/changesets/2026-12-09-key-unlock-prompt-inbox.md).

`host.proto`: `HostPromptEvent.session_id` (9) and `.operation` (10), with `enum HostPromptOperation`
mirroring `tddy_ssh_key::KeyOperation` value-for-value. `activity.proto`:
`SESSION_NOTIFICATION_SOURCE_PENDING_PASSPHRASE = 7`, `SessionNotificationEvent.passphrase = 14`
(`PassphraseNotice`) and its own `enum PassphraseOperation` — a local mirror, because importing
`host.proto` from `activity.proto` breaks the generated host service module. Regenerated in Rust
and TypeScript.
