# Changeset: a removed or cleared worktree takes its Bazel cache with it

**Date**: 2026-12-26
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 3 — one library crate plus one wiring call each in two more, spawned-process and remote-shell seams
**Snapshot mode:** full

## Initial Discovery

[2026-12-26-worktree-bazel-cache-cleanup-initial-discovery.md](./2026-12-26-worktree-bazel-cache-cleanup-initial-discovery.md)

## Prerequisites

- ⚠ `packages/tddy-worktree-service/docs/code-issues/oversized-file-service.md` — `service.rs` is over
  budget and has open dependents: this change does not touch it. The calls go into the library functions
  behind the RPCs, which also covers the callers that do not come through the RPC.
- ⚠ [2026-12-22-bazel-tests-tddy-worktree-service.md](../todo/2026-12-22-bazel-tests-tddy-worktree-service.md) —
  the target-worktree suites need `tmux` and are not on Bazel; the target path is tested over `InMemoryShell`.

## Affected Packages

- `tddy-worktree-service`: the script, `bazel_cache`, the calls from remove and clean
- `tddy-session-activity`: the call from the `remove_dir_all` fallback
- `tddy-daemon`: the hourly task (wiring only)

PRD: [PRD-2026-12-26-worktree-bazel-cache-cleanup](../../ft/daemon/1-WIP/PRD-2026-12-26-worktree-bazel-cache-cleanup.md)

## State A → State B

**A**: a removed worktree's output base stays for ever; the disk cache is collected by idle servers only,
to 10 GB / 30 days.

**B**: one POSIX script, `packages/tddy-worktree-service/src/bazel_cache_gc.sh` (also
`scripts/bazel-cache-gc.sh`), owns the policy:

| Command | Does |
|---|---|
| `release <worktree>` | stops that worktree's idle Bazel server and deletes its output base |
| `sweep` | deletes the output bases whose workspace is gone and which no server uses |
| `trim` | deletes disk-cache entries unused for longer than the age |
| `gc` | `sweep`, then `trim` |
| `watch` | `gc` every five minutes |

The daemon runs `release` after each removal or clean, where the worktree was, and `gc` hourly on its own
host. The streak skills start `watch`.

## Acceptance tests

`packages/tddy-worktree-service/tests/bazel_cache_gc_acceptance.rs` (the script, over a temporary home with
stand-ins for `bazel`, `ps`, `df` and `sleep`), `tests/bazel_cache_release_acceptance.rs` (the in-process
paths), `src/bazel_cache.rs` and `src/target_worktrees.rs` (the shell paths).

## TODO

- [x] Record initial discovery
- [x] Cross-check code issues and `docs/dev/todo/`
- [x] Create PRD documentation
- [x] Create changeset (this document)
- [ ] Failing acceptance tests, self-reviewed
- [ ] TDD Green
- [ ] Bazel guide and skill text
- [ ] Validate changes, tests, production readiness, code quality
- [ ] Decision recorded: ready to wrap
