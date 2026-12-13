# Changeset: Cache host launch scripts on the roster

**Date**: 2026-12-13
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — proto contract change plus roster store, host service and task tools
**Snapshot mode:** full

## Affected Packages

- **tddy-host-roster**: script model, inline store in `host-roster.yaml`, embedded examples
- **tddy-service**: `HostService` RPCs for host launch scripts in `proto/host.proto`
- **tddy-host-service**: roster port handlers for those RPCs
- **tddy-daemon-rpc**: orchestrator task tools over the RPCs

## Summary

`RosterRecord` gains a per-host script set (host id, name, body, SHA-256,
target file name, updated time) persisted inline by `HostRosterStore`.
`HostService` gains put, get and example RPCs served through `RosterPort`, and
the orchestrator task tools expose them.

## Responsibility

This PR owns the script data model, its persistence, the embedded Coder and
SSH example scripts, the three RPCs and their task-tool surface.

## Boundaries

No target is contacted. No script is installed, probed or run. No session start
changes. Worktree-scoped scripts are node 5; its model change is made there,
not here, beyond a scope field this node does not add.

## Placement

**Streak:** `#host-launch` — n1 of 5
**Unit:** stack `host-launch` — position 1 of 5 (**n1** · n2 · n3 · n4 · n5)
**Base:** `master`
**Snapshot mode:** full — this worktree builds Rust normally
**Why stacked:** every later node consumes this node's stored scripts

## Dependencies

None. This is the stack root.

## Draft PR contract

The `HostScript` model and store round-trip plus the proto RPC surface with
failing acceptance tests, then the handlers and tools that make them pass in
this same PR.

## Green wave

**Wave:** 1 of 4
**Greenable independently:** yes — every test uses an in-memory roster store
**Concurrent with:** nothing else in wave 1
**Blocks:** n2, and through it the whole stack

## Prerequisites

- [2026-11-22-coder-target-resume-shows-no-progress.md](../todo/2026-11-22-coder-target-resume-shows-no-progress.md)
  — DURING: this streak is the batching half that entry leaves open; the entry
  is claimed by n3, not here.

## TODO

- [x] Record initial discovery
- [x] Create/update PRD documentation
- [x] Create changeset
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] USER REVIEW — acceptance tests
- [ ] Implement to green, validate, wrap
