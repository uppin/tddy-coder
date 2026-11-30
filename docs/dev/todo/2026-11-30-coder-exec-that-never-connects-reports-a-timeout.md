# 2026-11-30 — A Coder one-shot that never connects reports a timeout, not an unreachable target

**Category:** Future enhancement
**Source:** `fix/remote-clone-deadline` — a start on `mantasi/remote-big` failed with
`git clone … gave no answer within 60s` while every probe of that target said
`unreachable: version mismatch: client v2.33.5, server v2.38.11`.

`CoderShell::exec` (`packages/tddy-remote-shell/src/coder.rs`) already reports
`RemoteShellError::Unreachable` with the CLI's words when `coder ssh` **exits** without printing the
one-shot's start marker. When `coder ssh` instead **hangs** before the command starts, the call ends
only at the request's deadline and is reported `TimedOut` — naming the command, not the target.

That matters more now: a remote clone and fetch run under `REMOTE_GIT_TRANSFER_DEADLINE` (4 h), so a
connection that never comes up holds the start for the whole transfer deadline (or until the session
start deadline cancels it) and then blames `git clone`.

**Why deferred:** telling the two apart needs a second, short *connect* deadline that races the start
marker's arrival inside `CoderShell::exec` (and the equivalent in `SshShell`), plus a contract test
in `tddy-remote-shell`'s `contract` module — more than a small change to the clone fix. The home
probe and `test -d` that run just before the clone (each under the 60 s default) do catch a target
that is unreachable at that moment.

**Shape of the fix:** once `marker_arrived` has not fired within a connect bound (tens of seconds),
stop the child and return `Unreachable { detail: <what the CLI printed so far> }`; the command's own
deadline applies only from the marker on.
