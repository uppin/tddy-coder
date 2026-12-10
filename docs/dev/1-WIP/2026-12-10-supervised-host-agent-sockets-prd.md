# PRD: Find openssh and gcr ssh-agent sockets for an OS user

**Date**: 2026-12-10
**Type**: Bug fix (host service)

## Summary

The daemon-host agent lookup tries three runtime-dir sockets; systems whose agent publishes `$XDG_RUNTIME_DIR/openssh_agent` (OpenSSH's own agent) or `$XDG_RUNTIME_DIR/gcr/ssh` (GNOME's gcr) report "no agent reachable" while an agent is running — the target-side probe already knows both names. A locked key then fails its start naming a missing agent that exists.

## Acceptance criteria

- [ ] The daemon-host candidate list includes `openssh_agent` and `gcr/ssh`, in the target probe's order, with the existing socket-kind and permission semantics unchanged.
