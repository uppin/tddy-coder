# PRD — Give target agents tddy-tools send and monitor (#host-launch 4/5)

## What this PR delivers

A coding agent launched on a Coder or SSH target has a `tddy-tools` bash
script on its `PATH` whose `send` and `monitor` behave like the installed
Tddy Desktop's, so target agents report to their orchestrator the same way
local agents do.

## Acceptance criteria

- `tddy-tools send --to <session> "<text>"` on the target accepts the Desktop
  flags (`--to`, `--host`, `--reply-to`, text or `-` for stdin), prints a
  `message_id`, and the daemon follower delivers it to the orchestrator.
- `tddy-tools send` with bad usage exits non-zero and says why, as Desktop's
  does.
- `tddy-tools monitor` on the target prints orchestrator messages written to
  the session's worktree message file, in order, without repeating them.
- A target child's reporting guidance names `tddy-tools send`, not the
  hook-log append command.
- An unsupported subcommand fails naming that it is not available on a target.

## Out of scope

Per-worktree script overlays (node 5).
