# Changeset: refactor(task): give tddy-task an api of its values and the idle tracker a library

**Date**: 2026-12-27
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 3 — a new `:api` and a small library part, 4 callers
**Snapshot mode:** full
**PR**: `#1457` · **Branch**: `feature/flat-api/task-values` · **Title**: `refactor(task): give tddy-task an api of its values and the idle tracker a library (#flat-api 2/9)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-27-flat-api-task-values-initial-discovery.md).

## Affected Packages

- `packages/tddy-task` — deep_module
- `packages/tddy-daemon-kernel` — deep_module
- `packages/tddy-session-actions` — deep_module
- `packages/tddy-spawn` — deep_module
- `packages/tddy-worktree-service` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted; `crates.json` rows for new crates or parts
- `bazel/acceptance/flat-api-task-values.txt` — this node's acceptance list

## Summary

Moves the values of `tddy-task` into its `:api` and `IdleTimeoutTracker` into a library part, and moves the four callers that use only those onto them. `TaskRegistry`, `TaskContext` and the capture code stay in `tddy-task`. Cuts 4 allowlist row(s) ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour.

## Background

The allowlist only shrinks (§ Allowlist). Baseline 2026-12-27 (master with #1385): 540 rows (487 `P`, 53 `T`). This node is part of tranche 2 of the flat-dependency migration, `#flat-api`: each node gives one deep module an `:api` (or interface crate) of its values and existing traits, and cuts the rows whose callers, tests included, need nothing more. Rows that need an injected port and moved tests are tranche 3.

## Prerequisites

- None found in `docs/dev/todo/` or the touched packages' `docs/code-issues/` that this node runs into (scanned in the whole-work discovery).

## Responsibility

- `packages/tddy-task/api` — `:api`: `TaskId`, `TaskStatus` (with `is_terminal`), `ChannelKind`, `TaskLabels`, `Retention`, `TaskFilter`, `TaskState`, `TaskRegistryEvent`, the log and grep values, `ChildExit` / `ExitSender` / `ExitReceiver` / `exit_channel`, `CaptureChunk`, `ScreenSnapshot`
- `packages/tddy-task/idle` — **new library part** `tddy-task-idle` (row in `crates.json`): `IdleTimeoutTracker`, a clock-driven value with no I/O
- Deleting the rows P549, P515, P457, P577 from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py` (numbers never reused), and making the guard pass without them by cutting the edges.

## Boundaries

- No behaviour change: every existing test keeps its assertions; a test changes only its `use` paths and the targets it depends on.
- No new allowlist row, no class change in `crates.json` except a **new** row for a new crate or part, no edge from a deep module to another's implementation, no edge from a library or a library for tests to an interface or an implementation.
- A caller whose tests still need the implementation is not cut here; its row is listed under `## Decisions` as kept.

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P549` | `tddy-spawn` (deep_module) | `tddy-task` | 4,191 / 2,720 |
| `P515` | `tddy-session-actions` (deep_module) | `tddy-task` | 1,004 / 452 |
| `P457` | `tddy-daemon-kernel` (deep_module) | `tddy-task` | 5,628 / 4,029 |
| `P577` | `tddy-worktree-service` (deep_module) | `tddy-task` | 6,081 / 7,994 |

Edges this node **adds**: only edges to an `:api`, an interface crate, a library or a library for tests (rule 11), named per crate in its BUILD diff. It **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.

## Placement

**Streak:** `#flat-api` — n2 of 9
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust normally
**Why standalone:** depends on no node of the streak, and no node depends on it. It shares only `allowlist.json`, `guard_test.py` `MAY_STAY`, `crates.json` and `Cargo.lock` lines with other nodes; whichever merges second rebases.

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

None: this node depends on no other node of the streak.

## Draft PR contract

The first push of this PR (commit 2): the rows P549, P515, P457, P577 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-api-task-values.txt` listing the Bazel test targets of the crates it touches plus `//tools/flat-dependencies:guard_test` and `:lines_test`. `guard_test` is then **red** — it names each deleted row's edge as forbidden and unlisted — and that is the acceptance test this PR turns green.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes
**Blocks:** nothing

The streak's real dependency edges (`⇐` behaviour need):

```
n1 service-interface:   —   (standalone)
n2 task-values:         —   (standalone)
n3 credentials-values:  —
n4 session-store-api:   —
n5 actions-api:         —   (standalone)
n6 remote-shell-api:    ⇐ n3   (CoderCredentials holds SecretString)
n7 github-api:          ⇐ n4   (its traits return WorkflowError)
n8 ssh-key-api:         ⇐ n6   (KeyRefusal holds ShellAddress), n3
n9 fs-entry-points:     —   (standalone)
```

Units: stack `credentials-values` — n3 · n6 · n8 (waves 1 2 3); stack `session-store-api` — n4 · n7 (waves 1 2); standalone n1, n2, n5, n9.
Streak order: wave 1 n1, n2 (the orchestrator's biggest-cut-first readying order), n3 (2 transitive dependents), n4 (1), n5, n9 (0) · wave 2 n6, n7 · wave 3 n8. n9 is labelled last (see `## Decisions`).

## Scope

- [x] The new targets of § Responsibility, each with its `crates.json` row when it is a crate or part, and a README first paragraph naming its class (rule 6) — the `:api` and the idle part hold what the four edges need; the rest of § Responsibility's list follows with the rows it unblocks (see the PR's `## Decisions`)
- [x] Each caller of § Flat-dependency classification: BUILD `deps`/`dev_deps` and Cargo deps switched, paths rewritten
- [x] Rows deleted from `allowlist.json` and `MAY_STAY`; guard green
- [x] Guide § Metrics / § Allowlist numbers updated (rows before → after)

## Technical Changes

### State A (Current)

`tddy-spawn`, `tddy-session-actions`, `tddy-daemon-kernel` and `tddy-worktree-service` depend on `tddy-task` for `TaskStatus`, the child-exit channel and the idle tracker only. See the discovery companion for the items each caller uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; behaviour is unchanged.

### Delta

- `tddy-task/api` with the values; `tddy-task` re-exports them.
- `tddy-task/idle` with `IdleTimeoutTracker`; `tddy-task` re-exports it.
- The four callers switch BUILD and Cargo deps and their paths.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit (the deleted rows' edges are forbidden), green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-api-task-values.txt` — the touched crates' own suites, green before (baseline) and after: the refactor changes no behaviour.

## Testing Plan

Bazel only, scoped to this node's acceptance list plus the guard and lines tests; never `--all`. CI is the authority on the whole workspace. Before every push: `rustfmt --check` on the changed `.rs` files.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no product behaviour changes; the guard is the acceptance test.
- **Policy** (operator, via the orchestrator, 2026-12-27): a shared library is the `library` / `contract` class only; every other target is reached through an `:api` or interface.
- **`IdleTimeoutTracker` is a library**, not part of the `:api`: it keeps a `Mutex<Instant>`, which an interface may not.
- **`TaskRegistry` and the task-body context stay**: they keep state; whether they become traits is tranche 3 (24 rows wait on a `Tasks` port and moved tests).
- **The `:api` holds what the four edges need** (green, 2026-12-27): `TaskStatus` and the child-exit channel. `TaskRegistryEvent` cannot move while it carries `Arc<TaskHandle>`, which keeps state — the reasoning of the `IdleTimeoutTracker` decision applies; the remaining values of § Responsibility (`TaskId`, `ChannelKind`, `TaskLabels`, `Retention`, `TaskFilter`, `TaskState`, the log/grep values, `CaptureChunk`, `ScreenSnapshot`) stay in the implementation and follow with the rows they unblock (tranche 3). The child-exit channel's tests stay with `tddy-task`: an `:api` target is a `rust_library` alone and carries no test target.

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge
- [ ] Validate changes
- [ ] Wrap docs
