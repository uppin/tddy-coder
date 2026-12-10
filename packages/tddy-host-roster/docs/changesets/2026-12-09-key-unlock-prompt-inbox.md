# 2026-12-09 — The roster's source literal for pending passphrases

**Type:** Feature

`#key-unlock` node 2 (PR #1188). See [the cross-package entry](../../../../docs/dev/changesets/2026-12-09-key-unlock-prompt-inbox.md).

`activity.rs` gains the full-field literal for the new `SessionNotificationSource::PendingPassphrase`
alongside the existing sources. The file is over the 500-line budget and stays so — the split is
recorded in `docs/code-issues/oversized-file-activity.md`, deferred until the `#key-unlock` stack
lands (later nodes touch the same rollout).
