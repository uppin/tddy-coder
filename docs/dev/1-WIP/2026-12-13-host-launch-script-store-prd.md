# PRD — Cache host launch scripts on the roster (#host-launch 1/5)

## What this PR delivers

An orchestrator can store a named bash launch script for a host on that host's
roster entry, read it back, and start from an embedded example for the host's
kind (Coder workspace or plain SSH). Scripts carry no secrets and no real-host
data in the examples.

## Acceptance criteria

- Putting a script for a host on the caller's roster stores its body inline in
  `host-roster.yaml`, with its SHA-256 hash, target file name and update time.
- Getting a host's scripts returns every stored script with its hash; a host
  with none returns an empty set, not an error.
- Putting a script for a host that is not on the caller's roster fails and
  stores nothing.
- Asking for an example returns the Coder example for a Coder host and the SSH
  example for an SSH host; neither contains a host name, token or path from a
  real machine.
- The orchestrator task tools expose the same put, get and example operations.

## Out of scope

Installing anything on a target (node 2), starting a session (node 3).
