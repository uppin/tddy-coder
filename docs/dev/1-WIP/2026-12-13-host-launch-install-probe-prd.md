# PRD — Install and probe host launch scripts on the target (#host-launch 2/5)

## What this PR delivers

An orchestrator can install a host's cached launch scripts onto that host at
`~/.tddy/bin` and test them there with a dry probe that starts no agent, so a
script is proven on the actual host before any session depends on it.

## Acceptance criteria

- Installing writes each cached script to `~/.tddy/bin/<name>` on the target,
  makes it executable, and records the installed hash on the roster entry.
- A probe run executes `~/.tddy/bin/tddy-start-session --probe` on the target
  and returns its output; it starts no agent and creates no worktree.
- Installing for a host with no cached scripts fails and writes nothing.
- A target that cannot be reached fails with the shell's own error; no hash is
  recorded as installed.
- A script whose cached hash changed after install reports not-installed
  until it is installed again.

## Out of scope

Starting a session through the script (node 3).
