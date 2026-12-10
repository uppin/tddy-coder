# 2026-12-09 — A pending key passphrase sounds and routes to its session

**Type:** Feature

`#key-unlock` node 2 (PR #1188). See [the cross-package entry](../../../../docs/dev/changesets/2026-12-09-key-unlock-prompt-inbox.md).

`desktop_notice_for` sounds a `PENDING_PASSPHRASE` attention notification the way it sounds a
pending question, and routes it to its session; a focused window on that session suppresses it, by
the existing focus rule.
