# 2026-12-13 — A target agent reports with tddy-tools send and monitor

- A coding agent launched on a Coder or SSH target finds a `tddy-tools`
  bash shim on its `PATH`, installed per session into the worktree's
  `.tddy/bin/` with that session's hook token and log paths baked in.
  `send` accepts the Desktop flags (`--to`, `--host`, `--reply-to`, text
  or `-` for stdin), prints a `message_id`, and appends the report to the
  worktree's hook log for the daemon's follower; `monitor` prints the
  orchestrator messages the daemon appends to `.tddy/messages.jsonl`.
- A target child's reporting guidance names `tddy-tools send`, never the
  hook-log append; a report reaches the orchestrator under the very id
  the child printed. Anything but `send` and `monitor` fails naming that
  it is not available on a target.

(#1238, `#host-launch` 4/5)
