# 2026-11-30 — A running remote call is visible, and a dead start stops it on the target

**Type:** Bug Fix

Cross-package entry: [docs/dev/changesets](../../../docs/dev/changesets/2026-11-30-remote-call-visibility-and-cleanup.md).

This package: `AttachmentProgressSink::remote_call_activity(StartRemoteCallActivity)` tells a
start's stream what a command on its target is doing while it runs — `started`, then each stderr
line, under one `call_id` — beside the `remote_call` it sends when the call ends. A closed receiver
is ignored, as for every other report.
