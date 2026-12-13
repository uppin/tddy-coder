# PRD — Install per-worktree scripts on each new target worktree (#host-launch 5/5)

## What this PR delivers

A worktree on a Coder or SSH target can carry its own script set, cached per
host and repository, and the host's start script installs that set into the
new worktree before the agent launches, so repo-specific tooling is present
from the first command.

## Acceptance criteria

- Putting a worktree script for a host and repository stores it on the roster
  beside the host scripts, keyed by that repository.
- A one-call start for a new worktree of that repository installs the set
  into `<worktree>/.tddy/bin` before the agent starts, inside the same one
  remote call.
- The launched agent's `PATH` finds the worktree's `tddy-tools` and scripts
  before the host-wide ones.
- A repository with no cached worktree set starts exactly as node 3 left it,
  with no extra remote call.
- A host script set never writes into a worktree, and a worktree set never
  writes into `~/.tddy/bin`.

## Out of scope

Nothing in the approved streak follows this node.
