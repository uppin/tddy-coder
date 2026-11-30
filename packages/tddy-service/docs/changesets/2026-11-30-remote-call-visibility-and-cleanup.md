# 2026-11-30 — A running remote call is visible, and a dead start stops it on the target

**Type:** Bug Fix

Cross-package entry: [docs/dev/changesets](../../../docs/dev/changesets/2026-11-30-remote-call-visibility-and-cleanup.md).

This package: `StartSessionEvent.remote_call_activity` (field 9) carries
`StartRemoteCallActivity { call_id, oneof started(StartRemoteCallStarted{host, command}),
stderr_line }`, all of it under the `call_id` (field 7) that the call's ending `StartRemoteCall`
carries. See [start-session-phases.md](start-session-phases.md).
