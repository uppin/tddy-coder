# 2026-11-30 — A running remote call is visible, and a dead start stops it on the target

**Type:** Bug Fix

Cross-package entry: [docs/dev/changesets](../../../docs/dev/changesets/2026-11-30-remote-call-visibility-and-cleanup.md).

This package: `RemoteShell::exec_observed(request, observer)` with `ExecObserver::stderr_line`
(default: tells nothing), `RemoteCallId`/`RemoteCallStart` and the defaulted
`RemoteCallSink::started`/`output`; `RecordedShell` allocates a fresh id per call, tells `started`
before the call runs, forwards each observed line (scrubbed, cut to the 400-character tail) and
reports the end under the same id. Coder's one-shot wrapper writes the command's process group to
a pgid file on the workspace, and a call dropped before its command ended runs a stop one-shot that
`TERM`s the group and `KILL`s it after 2 s (`RemoteGroupGuard`, `coder/remote_group.rs`); its
`exec_observed` tells the merged pty stream's lines (the start marker never). Local and ssh tell
their stderr lines; the in-memory double gained `complains_then_hangs`.
