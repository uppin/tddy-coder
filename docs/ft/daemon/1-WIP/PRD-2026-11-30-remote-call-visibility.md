# PRD: a start's running remote call is visible, and a dead start stops it

**Date**: 2026-11-30
**Status**: 🚧 Draft (changeset `docs/dev/1-WIP/2026-11-30-remote-call-visibility-and-cleanup.md`)
**Area**: daemon — session start on a target (SSH host, Coder workspace)

## Problem

A start on a Coder workspace hung for its whole 600 s deadline in a clone that was waiting for
Coder external auth. Its `GetSessionStart` record listed no clone, so neither the operator nor the
orchestrating agent could see what it waited on or the URL the prompt printed. After the start
failed, the clone kept running on the workspace for hours.

## Requirements

1. **A running call is reported.** While a start runs a command on its target, its stream carries
   `remote_call_activity`: once when the call begins (target, command), then each stderr line the
   command writes, as it writes it. The call's existing `remote_call` report, when it ends, carries
   the same `call_id`.
2. **The record names what is in flight.** `GetSessionStart` lists `in_flight_remote_calls` —
   `call_id`, `host`, `command`, `last_stderr` — for calls begun and not ended. A start that died
   mid-call keeps it there.
3. **A dead start says what it waited on.** A start past its deadline fails `DEADLINE_EXCEEDED`
   naming its step **and** the call still running with its last stderr line, e.g.
   ``…; it was on its worktree step; `git clone https://github.com/acme/widgets.git …` on coder
   target ada/remote-big was still running, last saying: Open the following URL to authenticate
   with Git: https://…/external-auth/github``.
4. **Nothing is left running on the target.** When a start is cancelled (`CancelTask`) or exceeds
   its deadline, a Coder command it was running is stopped on the workspace — its whole process
   group, `TERM` then `KILL` — not just the local client.
5. **A cancel is honoured promptly.** A start whose step does not look at its cancel is dropped
   after the cancel grace (`START_CANCEL_GRACE`, 30 s) and ends `CANCELLED`, instead of running on
   to its deadline.
6. **No credential is shown.** Every command and stderr line is scrubbed of credentials before it is
   streamed or recorded.

## Out of scope

- Failing fast on an authentication prompt and telling the operator what to do (n20, stacked on this).
- Changing the 600 s start deadline (see `docs/dev/todo/2026-11-30-session-start-deadline-cuts-a-long-remote-clone.md`).
- Remote process-group cleanup for SSH targets.

## Acceptance

See the changeset's *Acceptance Tests* table.
