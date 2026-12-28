# Changeset: refactor(task): move the job runners onto the Tasks port

**Date**: 2026-12-28
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 4
**Snapshot mode:** full
**PR**: `#1479` · **Branch**: `feature/flat-ports/task-jobs` · **Title**: `refactor(task): move the job runners onto the Tasks port (#flat-ports 9/16)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-28-flat-ports-task-jobs-initial-discovery.md).

## Affected Packages

- `packages/tddy-task` — deep_module
- `packages/tddy-actions` — deep_module
- `packages/tddy-bsp` — deep_module
- `packages/tddy-build` — deep_module
- `packages/tddy-semantic-index` — deep_module
- `packages/tddy-session-catalog` — deep_module
- `packages/tddy-session-store` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted; `crates.json` rows for new parts
- `bazel/acceptance/flat-ports-task-jobs.txt` — this node's acceptance list

## Summary

Moves the crates that run jobs as tasks — `tddy-actions`, `tddy-build`, `tddy-session-store`, `tddy-session-catalog`, `tddy-semantic-index`, `tddy-bsp` — onto the `Tasks` port. Cuts 6 allowlist row(s) ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour.

## Background

The allowlist only shrinks (§ Allowlist). Baseline (master with #1385): 540 rows; tranche 2 (`#flat-api`, #1456–#1464) cuts 89. Tranche 3, `#flat-ports`, cuts the rows whose cut is ready now: values and existing traits into `:api`s, and **ports** — a trait in the target's `:api`, the implementation injected by a wiring crate — with tests that need the real implementation moved to wiring test packages.

## Prerequisites

- [`2026-12-25-flat-dependencies-split-order.md`](../todo/2026-12-25-flat-dependencies-split-order.md) — ⚠ DURING: callers over 10,000 lines (`tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-agent-launch`, `tddy-session-activity`, `tddy-tool-engine`, `tddy-host-service`) get only parameter, type and `use` changes here; no net growth.

## Responsibility

- No new target: uses n1's `Tasks` port and fake
- Deleting the rows P413, P430, P539, P522, P511, P427 from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py`, and making the guard pass by cutting the edges — production and tests both (a row dies only when both are clean).

## Boundaries

- No behaviour change: tests keep their assertions; a test changes only its `use` paths, the targets it depends on, the fake it is given, or the package it lives in.
- No new allowlist row (a production edge turned test-only is a new `T` row, forbidden), no edge from a deep module to another's implementation, no `library` / `library_for_tests` depending on an interface or an implementation.
- A port is implemented by its owner and injected only by wiring (`tddy-daemon`, `tddy-coder-cli`, `tddy-tools-cli`, `tddy-sandbox-app`).

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P413` | `tddy-actions` (deep_module) | `tddy-task` | 1,714 / 1,110 |
| `P430` | `tddy-build` (deep_module) | `tddy-task` | 1,676 / 2,058 |
| `P539` | `tddy-session-store` (deep_module) | `tddy-task` | 1,142 / 215 |
| `P522` | `tddy-session-catalog` (deep_module) | `tddy-task` | 555 / 687 |
| `P511` | `tddy-semantic-index` (deep_module) | `tddy-task` | 489 / 483 |
| `P427` | `tddy-bsp` (deep_module) | `tddy-task` | 738 / 489 |

Edges this node **adds**: only to an `:api`, an interface, a contract, a library or a library for tests (rule 11), named per crate in its BUILD diff; **no allowlist row**.

## Placement

**Streak:** `#flat-ports` — p9 of 16
**Unit:** stack `task` — position 2 of 3 (p1 · **p9** · p15), on top of #1457 (flat-api n2)
**Base:** `feature/flat-ports/task-port`
**Snapshot mode:** full
**Why stacked:** it compiles against what p1 puts in the `:api`

## Dependencies

What each node this PR depends on delivers. These surfaces are **theirs**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| #1457 (flat-api n2) (`feature/flat-api/task-values`) | its `:api` / interface | this PR extends or names it | change that node's surface; fixes it needs go into this PR, never down |
| `p1` task-port (`feature/flat-ports/task-port`) | its `:api` additions — rows P482, P484, P440, T70 cut | this PR's code names them | change p1's api or re-add a row it cut |

## Draft PR contract

Commit 2: the rows P413, P430, P539, P522, P511, P427 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-ports-task-jobs.txt` (the touched crates' test targets plus `//tools/flat-dependencies:guard_test` and `:lines_test`). `guard_test` is then **red**, naming each deleted row's edge — the acceptance test this PR turns green.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** once #1457 (flat-api n2), p1 is green
**Blocks:** p15

The streak's dependency edges (`⇐` behaviour need; flat-api nodes are tranche 2, in flight):

```
p1 task-port:               ⇐ flat-api flat-api n2
p2 kernel-config:           —
p3 sandbox-values:          —
p4 build-contract:          ⇐ flat-api flat-api n5
p5 changeset-format:        ⇐ flat-api flat-api n7, top of stack session-store-api
p6 discovery-vocabulary:    —
p7 specs-files:             —
p8 activity-leaf:           ⇐ flat-api flat-api n1
p9 task-jobs:               ⇐ p1, flat-api flat-api n2
p10 kernel-users:           ⇐ p2
p11 sandbox-ports:          ⇐ p3
p12 build-engine-port:      ⇐ p4, flat-api flat-api n5
p13 changeset-store-port:   ⇐ p5, flat-api flat-api n7, top of stack session-store-api
p14 discovery-ports:        ⇐ p6
p15 task-terminals:         ⇐ p1, p9, flat-api flat-api n2
p16 kernel-peers:           ⇐ p2, p10
```

Units: stack `task` — p1 · p9 · p15 on `feature/flat-api/task-values`; stack `kernel` — p2 · p10 · p16 on `master`; stack `sandbox` — p3 · p11 on `master`; stack `build` — p4 · p12 on `feature/flat-api/actions-api`; stack `changeset` — p5 · p13 on `feature/flat-api/github-api`; stack `discovery` — p6 · p14 on `master`; standalone p7; stack `activity` — p8 on `feature/flat-api/service-interface`.
Streak order: wave 1 p1–p8 (blockers first), wave 2 p9–p14, wave 3 p15–p16. `[G]` shares the lane cap of 2 with flat-api, whose nodes keep priority; p2's stack waits for flat-api n1 on master (see `## Decisions`).

## Scope

- [x] The new targets of § Responsibility, each part with its `crates.json` row and a README first paragraph naming its class — none: § Responsibility plans no new target, and the `Tasks` port, its fake and the handle types are p1's
- [x] Each caller in § Flat-dependency classification moved (production and tests), BUILD and Cargo deps switched
- [x] Ports injected by wiring; moved tests green in their new package — the tests were not moved; they run on the contract's `MemTasks` where they ran on the registry
- [x] Rows deleted from `allowlist.json` and `MAY_STAY`; guard green
- [ ] Guide § Metrics / § Allowlist numbers updated — withheld: the operator's no-row-counts rule (2026-12-28) forbids row totals in docs; the deleted rows are named by id above

## Technical Changes

### State A (Current)

Six crates own or reach a `TaskRegistry` to run jobs; `tddy-session-store` keeps static per-session registries in `session_actions/runtime.rs`. See the discovery companion for the items each caller uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; behaviour is unchanged.

### Delta

- Each crate takes `Arc<dyn Tasks>` (or a `TasksFactory`) from its caller; `tddy-session-store`'s static registries become one injected factory.
- Tests use the fake.
- `tddy-daemon`, `tddy-tools-cli` and `tddy-coder-cli` inject.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit, green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-ports-task-jobs.txt` — green before and after (refactor).

## Testing Plan

Bazel only, scoped to this node's acceptance list plus the guard and lines tests; never `--all`. CI is the authority on the workspace. `rustfmt --check` on changed files before every push.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no behaviour change; the guard is the acceptance test.
- **Policy** (operator via the orchestrator, 2026-12-27): shared libraries are the `library` / `contract` classes only; `tddy-fs-contract` is the one shared Fs port.
- **Tranche-3 scope** (orchestrator GO 2026-12-27; decided by this streak): the 84 rows whose cut is ready now; the other 98 rows of the 11 targets go to tranche 4, reasons in the discovery companion.
- **The static per-session registries go**: replaced by an injected factory; behaviour (one registry per session) is kept and covered by the existing tests.

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge
- [ ] Validate changes
- [ ] Wrap docs
