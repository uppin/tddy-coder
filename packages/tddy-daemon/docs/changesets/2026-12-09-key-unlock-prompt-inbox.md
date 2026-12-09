# 2026-12-09 — The prompt registry tells the notification bus about its prompts

**Type:** Feature

`#key-unlock` node 2 (PR #1188). See [the cross-package entry](../../../../docs/dev/changesets/2026-12-09-key-unlock-prompt-inbox.md).

`mount_host/open_shared.rs` builds the host prompt registry with
`with_lifecycle_sink(PassphraseNoticePublisher::new(...))` — the session-notification bus, the
config's GitHub-user → OS-user map, the sessions-base resolver, the coding-agent registry for
labelling, and the daemon's instance id. One wiring point; everything the publisher does lives in
`tddy-session-lifecycle`.
