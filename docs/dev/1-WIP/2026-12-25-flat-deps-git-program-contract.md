# Changeset: refactor(git-exec): pass the resolved git program as a contract value to the lowest eight crates

**Date**: 2026-12-25
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 4 — 8 crate(s), 8 allowlist row(s) cut, a new contract part + constructor/port threading across crate boundaries
**Snapshot mode:** full
**PR**: [#1372](https://github.com/uppin/tddy-coder/pull/1372) · **Branch**: `feature/flat-deps/git-program-contract` · **Title**: `refactor(git-exec): pass the resolved git program as a contract value to the lowest eight crates (#flat-deps 2/15)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-25-flat-deps-git-program-contract-initial-discovery.md).

## Affected Packages

- `packages/tddy-agent-backend` — deep_module
- `packages/tddy-code-restructuring` — deep_module
- `packages/tddy-git` — deep_module
- `packages/tddy-git-exec` — deep_module
- `packages/tddy-presenter` — deep_module
- `packages/tddy-sandbox` — deep_module
- `packages/tddy-session-worktree` — deep_module
- `packages/tddy-subagent-worktree` — deep_module
- `packages/tddy-zed-extensions` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted
- `bazel/acceptance/flat-deps-git-program-contract.txt` — this node's acceptance list

## Summary

Cuts 8 deep → deep edge(s) of the flat-dependency allowlist ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour. The eight crates stop calling `tddy_git_exec::git_command()` and take a `GitProgram` from their caller (constructor field or argument); BUILD `deps` swap to `//packages/tddy-git-exec/contract`. Callers still on a row resolve with `tddy_git_exec::resolve_git_program()` until their own node. Tests build a `GitProgram` from `TDDY_GIT_BIN` through a `tddy-git-exec-contract` test constructor or `tddy-testing-commons`, never through `tddy-git-exec`.

## Background

The allowlist only shrinks (§ Allowlist). Baseline 2026-12-25: 661 rows (592 `P`, 69 `T`), 546 visible to the guard. This node is part of tranche 1 of `#flat-deps` — the leaf deep modules (`tddy-fs`, `tddy-git-exec`, `tddy-stdio`, `tddy-metrics`, `tddy-automations`), whose ports need no other module's port, plus the dead edges.

## Prerequisites

- [`2026-12-25-flat-dependencies-split-order.md`](../todo/2026-12-25-flat-dependencies-split-order.md) — **⚠ DURING**: a package this node touches is over 10,000 lines; treatment `none` (rule 10) — the node adds signature threading only, net production lines ≈ 0, and the split stays with that entry.

## Responsibility

- `packages/tddy-git-exec/contract` (Cargo `tddy-git-exec-contract`, class `contract`): a `GitProgram` value (the resolved executable path, `Clone + Debug`) and `GitProgram::command(&self) -> std::process::Command` / `tokio_command()` that do no env read and no resolution. `tddy-git-exec` keeps `GIT_BIN_ENV` and the one resolver (`resolve_git_program`), returning a `GitProgram`; `git_command()` becomes a wiring-side convenience.
- Deleting the rows `P495`, `P551`, `P439`, `P471`, `P579`, `P545`, `P415`, `T64` from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py` (numbers never reused), and making the guard pass without them by cutting the edges.

## Boundaries

- No behaviour change: every existing test keeps its assertions; a test only changes where it builds a filesystem/program/endpoint.
- No new allowlist row, no class change in `crates.json` except a **new** row for a new part, no edge from a deep module to another's implementation, no edge from a library for tests to anything but libraries and contracts.
- Rows that `waits_for` `#1343`/`#1345`/`#1346` are not touched (tranche 3, after the `#bazel-rust-3` stack lands).
- Does not split oversized packages (rule 10 treatment `none`).

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P495` | `tddy-sandbox` (deep_module) | `tddy-git-exec` | 2,421 / 1,914 |
| `P551` | `tddy-subagent-worktree` (deep_module) | `tddy-git-exec` | 1,379 / 2,404 |
| `P439` | `tddy-code-restructuring` (deep_module) | `tddy-git-exec` | 39,687 / 42,292 |
| `P471` | `tddy-git` (deep_module) | `tddy-git-exec` | 2,018 / 1,557 |
| `P579` | `tddy-zed-extensions` (deep_module) | `tddy-git-exec` | 3,515 / 3,326 |
| `P545` | `tddy-session-worktree` (deep_module) | `tddy-git-exec` | 1,054 / 2,578 |
| `P415` | `tddy-agent-backend` (deep_module) | `tddy-git-exec` | 8,692 / 6,071 |
| `T64` | `tddy-presenter` (deep_module) | `tddy-git-exec` | 3,733 / 1,379 |

Edges this node **adds**: only edges to a contract part or an `:api` (rule 11) — named per crate in its BUILD diff. It **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.

## Placement

**Streak:** `#flat-deps` — n2 of 15
**Unit:** stack `git-program-contract` — position 1 of 2 (**n2** · n7)
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** root of the stack: every later batch consumes the contract this node adds

## Dependencies

None — no node of the streak delivers anything this PR consumes.

## Draft PR contract

The first push of this PR (commit 2): the rows P495, P551, P439, P471, P579, P545, P415, T64 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-deps-git-program-contract.txt` listing the Bazel targets of the crates it touches plus `//tools/flat-dependencies:guard_test`. `guard_test` is then **red** — it names each deleted row's edge as forbidden and unlisted — and that is the acceptance test this PR turns green.

## Green wave

**Wave:** 1 of 10
**Greenable independently:** yes — depends on no node
**Concurrent with:** the other wave-1 nodes
**Blocks:** n7

The streak's real dependency edges (`⇐` behaviour need):

```
n1 fs-contract:                 —
n2 git-program-contract:        —
n3 dead-edges:                  —   (standalone)
n4 stdio-contract:              —   (standalone)
n5 metrics-automations-contract: —  (standalone)
n6 fs-lower-crates:             ⇐ n1
n7 git-program-callers:         ⇐ n2
n8 fs-code-restructuring:       ⇐ n1, n6
n9 fs-changeset-crates:         ⇐ n1, n6, n8
n10 fs-agent-backend-crates:    ⇐ n1, n6, n8, n9
n11 fs-workflow-recipes:        ⇐ n1 … n10 (fs stack)
n12 fs-daemon-kernel:           ⇐ n1 … n11 (fs stack)
n13 fs-worktree-service:        ⇐ n1 … n12 (fs stack)
n14 fs-session-activity:        ⇐ n1 … n13 (fs stack)
n15 fs-agent-launch:            ⇐ n1 … n14 (fs stack)
```

Units: stack `fs-contract` — n1 · n6 · n8 · n9 · n10 · n11 · n12 · n13 · n14 · n15 (waves 1 2 3 4 5 6 7 8 9 10); stack `git-program-contract` — n2 · n7 (waves 1 2); standalone n3, n4, n5.
Streak order = waves concatenated, blockers first: wave 1 n1 (9 transitive dependents), n2 (1), n3, n4, n5 (0) · wave 2 n6 (8), n7 (0) · waves 3–10 n8 … n15.
Each fs batch is a behaviour need on the one below it: a batch's crates are called by the next batch's crates, which must pass the `Fs` the lower batch now requires.

## Scope

- [ ] Contract/`:api` surface named in § Responsibility (if any), with its `crates.json` row and README first paragraph naming its class (rule 6)
- [ ] Each crate of § Flat-dependency classification: BUILD `deps`/`dev_deps` and Cargo deps switched, call sites threaded, tests on `tddy-fs-testing` / contract test constructors
- [ ] Rows deleted from `allowlist.json` and `MAY_STAY`; guard green
- [ ] Guide § Metrics / § Allowlist numbers updated (rows before → after)

## Technical Changes

### State A (Current)

8 allowlist rows stand for edges from the crates above to `tddy-git-exec`; see the discovery companion for the items each crate uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; Cargo builds unchanged in behaviour.

### Delta

The eight crates stop calling `tddy_git_exec::git_command()` and take a `GitProgram` from their caller (constructor field or argument); BUILD `deps` swap to `//packages/tddy-git-exec/contract`. Callers still on a row resolve with `tddy_git_exec::resolve_git_program()` until their own node. Tests build a `GitProgram` from `TDDY_GIT_BIN` through a `tddy-git-exec-contract` test constructor or `tddy-testing-commons`, never through `tddy-git-exec`.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit (the deleted rows' edges are forbidden), green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-deps-git-program-contract.txt` — the touched crates' own suites, green before (baseline) and after: the refactor changes no behaviour.

## Testing Plan

Bazel only, scoped: `bzacc bazel/acceptance/flat-deps-git-program-contract.txt` (the clean-env runner of the list plus the guard). CI runs cargo. Before every push: `rustfmt --check` on changed `.rs` files; `#![allow(unexpected_cfgs)]` in any crate that uses the `tddy_bazel_api` cfg.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no product behaviour changes; the guard is the acceptance test.
- **Contract part over `:api`** where a library for tests must implement the port (`tddy-fs-testing` may depend on libraries and contracts only).

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [ ] TDD Green — cut every edge
- [ ] Validate changes
- [ ] Wrap docs
