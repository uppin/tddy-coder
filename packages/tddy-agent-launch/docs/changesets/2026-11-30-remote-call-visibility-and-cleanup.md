# 2026-11-30 — A running remote call is visible, and a dead start stops it on the target

**Type:** Bug Fix

Cross-package entry: [docs/dev/changesets](../../../docs/dev/changesets/2026-11-30-remote-call-visibility-and-cleanup.md).

This package: `ProgressCalls` (`cli_session_worktree.rs`) tells the start's stream what each
recorded call is doing while it runs — `remote_call_activity` `started`, then each stderr line,
under one `call_id` — through `AttachmentProgressSink::remote_call_activity`. `StartDeadline`
(`start_deadline.rs`) tracks the calls in flight in its relay: a `remote_call` for an id takes it
off, and `DEADLINE_EXCEEDED` names the call the start was still waiting on, with the last line it
said. A caller's cancel is watched in the same select: a start that ignores its token is given the
30 s grace, undone of what it returned, dropped otherwise, and reported `CANCELLED`.
