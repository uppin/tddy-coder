# The work-queue tool-armed schedule's fetch settles nobody's key

**Date:** 2026-12-10
**Status:** Open (unowned — `#1193` merged 2026-12-10 without closing it; `#vault-prompt` 5/5
removes the oversized-file blocker but settles vaults, not keys, so the gap below remains)

## What is deferred

A work schedule armed through the **work-queue tool** (`work_queue_schedule`, an agent's tool —
`DaemonStackTools`, `queue_legs.rs`) fires its merge or propagate through the engines with a
`GitEnvSource` whose key gate is `None`: its fetch runs as it always has, so a locked key not in
the agent fails with git's own `Permission denied` instead of the readable refusal naming the key,
the host and `ssh-add <key>` (`#key-unlock` 5/7).

The gate reaches every other queue fetch: the work-item git tools' fetch (the caller's session
owner, tested in `the_queue_fetch_asks_the_agents_session_owner`) and the land and propagate RPCs'
fetch (the calling operator). Schedules armed through the work-queue **RPC** fire with the gate
too — the gap is only the tool-armed path.

## Why

The gate reaches the tool path through `DaemonStackTools`, whose struct lives in
`packages/tddy-daemon-rpc/src/exec_tool/work_queue_tools.rs` — a recorded oversized file
(`oversized-file-work-queue-tools.md`, 523 lines, budget 500) this changeset's plan binds to add
nothing to. The two fields the gate needs (`git_key_gate`, the configured `git.ssh_command`)
would grow it past the recorded measure.

## What closes it

The file's own restructure (`oversized-file-work-queue-tools.md`, seam A: the `DaemonStackTools`
construction into `work_queue_tools/port.rs`), then the two fields ride the plumbing and
`queue_legs.rs` passes the host's gate — making the tool-armed schedule's fetch fail readably
like every other background fetch.
