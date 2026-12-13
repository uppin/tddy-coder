# PRD — Start a target session in one remote call (#host-launch 3/5)

## What this PR delivers

Starting or resuming a session on a Coder or SSH target makes one remote call
to the host's installed `tddy-start-session` script instead of about 25
`coder ssh` or `ssh` calls, and the start's streamed progress still names the
steps as they complete.

## Acceptance criteria

- A start on a target with an installed, hash-matching script makes exactly
  one remote shell call; the manifest it receives carries the slot files,
  prompt, hooks, agent argv and worktree.
- The manifest crosses stdin base64-encoded with an explicit length and end
  marker, and that framing is proven through a real pty on the Coder path.
- A start with no installed script, or a cached hash that differs from the
  installed hash, fails and names the explicit `legacy_connect` retry.
- A start with `legacy_connect` set uses the existing many-call path, and
  only then.
- Progress events still stream per phase, driven by the one call's output.

## Out of scope

The target `tddy-tools` shim (node 4) and per-worktree scripts (node 5).
