# 2026-12-21 — The interactive call is a recorded call, and recorded commands mask secret assignments

**Type:** Feature

PR [#1272](https://github.com/uppin/tddy-coder/pull/1272) (`#start-tab` 2/8).

`RemoteShell::interactive_call` (a provided trait method) returns the `InteractiveCommand` and,
from a recording shell, an `InteractiveCall`: `RecordedShell::interactive_call` allocates a call
id, tells its sink `started` with the scrubbed command head, and hands the call back for its caller
to settle once — `InteractiveCall::settle` reports the outcome with the elapsed duration and an
empty stderr tail; dropping it unsettled reports nothing. `PinnedAgentShell::interactive_call`
forwards with the pinned command. `RemoteCallOutcome` gains `Attached`: an interactive call whose
command started and keeps running.

`scrub_credentials` also masks secret assignments: a name containing `TOKEN`, `SECRET`, `PASSWORD`
or `PASSPHRASE`, or ending in `KEY`, keeps its name and has its value replaced by `***`, in the
bare, single- or double-quoted and login-shell-escaped (`'\''v'\''`) forms. Every recorded call
goes through `command_head`, so this covers `exec`, streamed and interactive calls alike.

Cross-package record: [2026-12-21-start-tab-launch-call.md](../../../../docs/dev/changesets/2026-12-21-start-tab-launch-call.md).
