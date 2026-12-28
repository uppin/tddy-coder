# 2026-12-27 — The LiveKit terminal suite is a rig, and the crate `tddy-e2e` is gone

**Type:** Refactor

`livekit/` (`tddy-e2e-livekit`) starts `tddy-coder` in a LiveKit room and drives its terminal from another participant.
`coder/` starts the program in daemon mode and in a room, and fails with the program's stderr when it ends early. The
crate `tddy-e2e` held only the in-process presenters of the suites this one replaces, and is removed; this directory
keeps the history of all packages below `packages/tddy-e2e`. `screen/` no longer has the segmented-echo helpers. See the
[cross-package entry](../../../../docs/dev/changesets/2026-12-27-livekit-terminal-suites-on-the-coder-rig.md).
