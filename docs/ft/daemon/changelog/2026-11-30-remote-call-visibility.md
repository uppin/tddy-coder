# 2026-11-30 — A start's running remote call is visible, and a dead start stops it

A start on a Coder workspace whose `GIT_ASKPASS` is `coder gitaskpass` hung in its clone: the
askpass printed the external-auth URL and blocked, and the start said nothing about it. Three
defects made that invisible and leaky, all fixed:

- A running call is reported. While a start runs a command on its target, its stream carries
  `remote_call_activity` — once as `started` (target, command), then one `stderr_line` per line
  the command writes — all under one `call_id`, which the call's ending `remote_call` carries too.
  `GetSessionStart` lists the calls begun and not ended as `in_flight_remote_calls`
  (`call_id`, `host`, `command`, `last_stderr`), and a start past its deadline fails
  `DEADLINE_EXCEEDED` naming the step it was on **and** the call still running with the last line
  it said.
- A caller's cancel (`TaskService.CancelTask`) is honoured even by a start whose step ignores its
  cancel token: the start has the same 30 s grace to come back with what it created (undone), and
  is then dropped and reported `CANCELLED`, instead of running on to the 600 s deadline.
- Nothing is left running on the target: a dropped Coder command — a deadline's grace-drop or a
  cancelled start — is stopped on the workspace, its whole process group, `TERM` then `KILL`.
  Every streamed command and stderr line is scrubbed of credentials before it leaves the transport.

Out of scope, on purpose: failing fast on an authentication prompt (n20,
[PR #1083](https://github.com/uppin/tddy-coder/pull/1083), stacked on this), changing the 600 s
start deadline, and remote process-group cleanup for ssh targets
(`docs/dev/todo/2026-11-30-ssh-oneshots-have-no-remote-group-cleanup.md`).
