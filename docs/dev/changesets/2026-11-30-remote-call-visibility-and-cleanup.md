# 2026-11-30 — A running remote call is visible, and a dead start stops it on the target

**Type:** Bug Fix

Work item n19; PR [1082](https://github.com/uppin/tddy-coder/pull/1082), stacked with n20
([1083](https://github.com/uppin/tddy-coder/pull/1083), fail fast on an auth prompt).

A start on a Coder workspace hung its whole 600 s deadline in a clone waiting on Coder external
auth, said nothing about what it waited on, and left the clone running on the workspace for hours
after it failed. Three defects, all fixed here:

1. **Visibility.** A call was told only when it ended. `RemoteShell::exec_observed(request,
   observer)` (`ExecObserver::stderr_line`) carries each stderr line out of the transport while the
   command runs; `RecordedShell` allocates a fresh `RemoteCallId` per call, tells `started` before
   the call runs and `output(id, line)` per line, and reports the end under the same id. Coder's
   one-shot tells the merged pty stream's lines (the start marker never); local and ssh tell their
   stderr lines; the in-memory double's `complains_then_hangs` reaches its observer before it
   hangs. `ProgressCalls` puts the activity on the start's stream
   (`AttachmentProgressSink::remote_call_activity`, `StartRemoteCallActivity` in the proto, field
   9).
2. **The dead start names what it waited on.** `StartLedgerRecord.in_flight_remote_calls`
   (`InFlightRemoteCall`: `call_id`, `host`, `command`, `last_stderr`, scrubbed and capped at 400
   characters, bounded like `remote_calls`) folds `remote_call_activity` and is cleared by the
   call's own `remote_call`. `StartDeadline` tracks the calls in its relay and appends ``;
   `<command>` on <host> was still running, last saying: <line>`` to `DEADLINE_EXCEEDED`.
3. **Leak and cancel.** The one-shot wrapper writes the command's process group into a pgid file
   on the workspace; dropping a call before its command ended runs a stop one-shot that `TERM`s
   the group and `KILL`s it after 2 s (`RemoteGroupGuard`, `coder/remote_group.rs`). A caller's
   cancel is watched in `StartDeadline`'s select: a start that ignores its token is given the
   30 s grace, undone of what it returned, dropped otherwise, and reported `CANCELLED`.

Out of scope: ssh one-shots have no remote group stop yet
(`docs/dev/todo/2026-11-30-ssh-oneshots-have-no-remote-group-cleanup.md`); the auth-prompt
classifier is n20's.

Package entries: [tddy-remote-shell](../../packages/tddy-remote-shell/docs/changesets/2026-11-30-remote-call-visibility-and-cleanup.md),
[tddy-agent-launch](../../packages/tddy-agent-launch/docs/changesets/2026-11-30-remote-call-visibility-and-cleanup.md),
[tddy-tool-engine](../../packages/tddy-tool-engine/docs/changesets/2026-11-30-remote-call-visibility-and-cleanup.md),
[tddy-session-files](../../packages/tddy-session-files/docs/changesets/2026-11-30-remote-call-visibility-and-cleanup.md),
[tddy-service](../../packages/tddy-service/docs/changesets/2026-11-30-remote-call-visibility-and-cleanup.md).
