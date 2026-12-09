# 2026-12-09 — The passphrase dialog says whose question it is, and until when

**Type:** Feature

`#key-unlock` node 2 (PR #1188). See [the cross-package entry](../../../../docs/dev/changesets/2026-12-09-key-unlock-prompt-inbox.md).

`useHostPromptAnswer(instanceId, active, sessionToken, promptId?)` binds the hook to one prompt and
keeps it when a later prompt lands on the same host's feed (frames are filtered on arrival, not by
taking the latest); without `promptId` the create-session and resume panes behave as before.
`HostPassphraseDialog` says the session the key is needed by, the operation, and when the host
stops waiting, when its caller knows them; the host-level sentence is unchanged.
