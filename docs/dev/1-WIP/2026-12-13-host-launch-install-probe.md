# Changeset: Install and probe host launch scripts on the target

**Date**: 2026-12-13
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — roster store change, HostService RPC and a remote-shell seam
**Snapshot mode:** full

## Affected Packages

- **tddy-host-roster**: installed-hash record on a host's script set
- **tddy-service**: install and probe RPCs in `proto/host.proto`
- **tddy-host-service**: install and probe through `ShellForHost`
- **tddy-daemon-rpc**: orchestrator task tools for install and probe

## Summary

Install copies each cached script to `~/.tddy/bin` on the host through its
remote shell and records the installed hash. Probe runs the start script's
`--probe` mode and returns its output, starting nothing.

## Responsibility

This PR owns target installation, the dry probe, and the installed-hash
record that node 3 checks before a one-call start.

## Boundaries

No session is started. The probe never launches an agent, clones or creates a
worktree. Script authoring stays node 1.

## Placement

**Streak:** `#host-launch` — n2 of 5
**Unit:** stack `host-launch` — position 2 of 5 (n1 · **n2** · n3 · n4 · n5)
**Base:** `feature/host-launch/script-store` (n1)
**Snapshot mode:** full — this worktree builds Rust normally
**Why stacked:** installs the scripts node 1 stores

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` script-store | script model, inline roster store, put/get RPCs and task tools | installs and probes those stored scripts | change the model, the examples or the put/get surface |

## Draft PR contract

The install and probe RPC surface plus failing acceptance tests over an
in-memory shell, then the handlers that make them pass in this same PR.

## Green wave

**Wave:** 2 of 4
**Greenable independently:** no — its tests exercise n1's store behaviour
**Concurrent with:** nothing; it waits on n1 green
**Blocks:** n3

## TODO

- [x] Record initial discovery
- [x] Create/update PRD documentation
- [x] Create changeset
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] USER REVIEW — acceptance tests
- [ ] Implement to green, validate, wrap
