# Changeset: Install per-worktree scripts on each new target worktree

**Date**: 2026-12-13
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — roster model extension, manifest change and start-script contract across crates
**Snapshot mode:** full

## Affected Packages

- **tddy-host-roster**: worktree script sets keyed by host and repository
- **tddy-service**: worktree scope on the script put/get RPCs
- **tddy-agent-launch**: worktree set in the start manifest, agent `PATH` order
- **tddy-host-service**: put/get handlers for the worktree scope

## Summary

The roster script model gains a worktree scope keyed by repository. The
one-call start manifest carries that set, the host start script installs it
into `<worktree>/.tddy/bin`, and the agent `PATH` puts the worktree first.

## Responsibility

This PR owns the worktree script scope, its storage key, the manifest
carriage and the install and `PATH` contract inside the one call. It also
upgrades the shipped example start scripts so they read the framed manifest,
place its files and install its worktree set (executable, byte-exact) before
they start the agent — the reference behaviour a tailored script copies.

## Boundaries

Host script storage, installation and probing stay nodes 1 and 2. The start
gate and legacy path stay node 3. The shim contract stays node 4.

## Placement

**Streak:** `#host-launch` — n5 of 5
**Unit:** stack `host-launch` — position 5 of 5 (n1 · n2 · n3 · n4 · **n5**)
**Base:** `feature/host-launch/tools-shim` (n4)
**Snapshot mode:** full — this worktree builds Rust normally
**Why stacked:** the overlay is installed by node 3's start script and its
`PATH` order builds on node 4's shim

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` script-store | script model and inline store | adds the worktree scope to that model | redesign host script storage |
| `n3` one-call-start | manifest and one-call install seam | carries the worktree set in the manifest | change the framing or legacy gate |
| `n4` tools-shim | `tddy-tools` in `~/.tddy/bin`, agent `PATH` | worktree bin is placed ahead of it | change the shim contract |

## Draft PR contract

The worktree scope on the model and RPCs plus failing acceptance tests, then
the manifest and `PATH` changes that make them pass in this same PR.

## Green wave

**Wave:** 4 of 4
**Greenable independently:** no — its tests exercise n3's one-call start
**Concurrent with:** n4 (flattened behind it in the stack line)
**Blocks:** nothing

## TODO

- [x] Record initial discovery
- [x] Create/update PRD documentation
- [x] Create changeset
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] Implement to green (contract 7/7 green; scoped suites green except one
  pre-existing n3 parity failure — `StartSessionRequest.legacy_connect`
  unaccounted in `start_session_args_parity`, untouched by this node;
  clippy clean on all touched packages)
- [ ] Validate, wrap
