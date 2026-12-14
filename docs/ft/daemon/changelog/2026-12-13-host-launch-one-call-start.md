# 2026-12-13 — A target session starts in one remote call

- Starting or resuming a session on a Coder or SSH target with an installed,
  hash-matching launch script makes exactly one remote call: the daemon sends
  one JSON manifest (slot files, prompt, hooks, agent argv, worktree) to
  `~/.tddy/bin/tddy-start-session` on the host and reads the launched session
  back from its answer.
- A missing or stale script fails the start and names the explicit
  `legacy_connect` retry, which keeps the previous many-call path; nothing
  falls back on its own. Progress still streams per phase from the one call's
  output.

(#1237, `#host-launch` 3/5)
