# Changeset: refactor(task): put the task registry behind a Tasks port and move the LSP chain onto it

**Date**: 2026-12-28
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 4
**Snapshot mode:** full
**PR**: `#1471` · **Branch**: `feature/flat-ports/task-port` · **Title**: `refactor(task): put the task registry behind a Tasks port and move the LSP chain onto it (#flat-ports 1/16)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-28-flat-ports-task-port-initial-discovery.md).

## Affected Packages

- `packages/tddy-task` — deep_module
- `packages/tddy-code-restructuring` — deep_module
- `packages/tddy-lsp` — deep_module
- `packages/tddy-lsp-executor` — deep_module
- `packages/tddy-zed-extensions` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted; `crates.json` rows for new parts
- `bazel/acceptance/flat-ports-task-port.txt` — this node's acceptance list

## Summary

Puts `TaskRegistry` behind a `Tasks` port in the task `:api`, moves the stateful handle types into a library part and an in-memory fake into a contract part, and moves the LSP chain (`tddy-lsp`, `tddy-lsp-executor`, `tddy-code-restructuring`, `tddy-zed-extensions`) onto the port. `TaskRegistry` implements `Tasks`; the wiring crates that build an `LspRegistry` pass it. Cuts 4 allowlist row(s) ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour.

## Background

The allowlist only shrinks (§ Allowlist). Baseline (master with #1385): 540 rows; tranche 2 (`#flat-api`, #1456–#1464) cuts 89. Tranche 3, `#flat-ports`, cuts the rows whose cut is ready now: values and existing traits into `:api`s, and **ports** — a trait in the target's `:api`, the implementation injected by a wiring crate — with tests that need the real implementation moved to wiring test packages.

## Prerequisites

- [`2026-12-25-flat-dependencies-split-order.md`](../todo/2026-12-25-flat-dependencies-split-order.md) — ⚠ DURING: callers over 10,000 lines (`tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-agent-launch`, `tddy-session-activity`, `tddy-tool-engine`, `tddy-host-service`) get only parameter, type and `use` changes here; no net growth.

## Responsibility

- `packages/tddy-task/api` (from flat-api n2) gains the `Tasks` port: `spawn_with(Box<dyn TaskBody>, TaskSpec)`, `get`, `get_by_str`, `list`, `list_matching`, `cancel_task`, `subscribe_list`, `list_and_subscribe`, `register`, `create_terminal_task`, and `TasksFactory::new_tasks()`; the `TaskBody` trait and the `TaskSpec` / `TaskId` values
- `packages/tddy-task/handle` — **new library part** `tddy-task-handle`: `TaskHandle`, `TaskContext`, `TaskChannel`, `TaskLog`, and `TaskStatus` / the exit channel moved down from the api (a library may not depend on an interface; the api re-exports them)
- `packages/tddy-task/contract` — **new contract part** `tddy-task-contract`: the in-memory `Tasks` fake for tests (a library for tests may not implement an `:api` trait)
- Deleting the rows P482, P484, P440, T70 from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py`, and making the guard pass by cutting the edges — production and tests both (a row dies only when both are clean).

## Boundaries

- No behaviour change: tests keep their assertions; a test changes only its `use` paths, the targets it depends on, the fake it is given, or the package it lives in.
- No new allowlist row (a production edge turned test-only is a new `T` row, forbidden), no edge from a deep module to another's implementation, no `library` / `library_for_tests` depending on an interface or an implementation.
- A port is implemented by its owner and injected only by wiring (`tddy-daemon`, `tddy-coder-cli`, `tddy-tools-cli`, `tddy-sandbox-app`).

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P482` | `tddy-lsp` (deep_module) | `tddy-task` | 2,022 / 3,352 |
| `P484` | `tddy-lsp-executor` (deep_module) | `tddy-task` | 1,031 / 1,981 |
| `P440` | `tddy-code-restructuring` (deep_module) | `tddy-task` | 41,479 / 44,093 |
| `T70` | `tddy-zed-extensions` (deep_module) | `tddy-task` | 3,498 / 3,499 |

Edges this node **adds**: only to an `:api`, an interface, a contract, a library or a library for tests (rule 11), named per crate in its BUILD diff; **no allowlist row**.

## Placement

**Streak:** `#flat-ports` — p1 of 16
**Unit:** stack `task` — position 1 of 3 (**p1** · p9 · p15), on top of #1457 (flat-api n2)
**Base:** `feature/flat-api/task-values`
**Snapshot mode:** full
**Why stacked:** it extends the `:api` that #1457 (flat-api n2) creates

## Dependencies

What each node this PR depends on delivers. These surfaces are **theirs**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| #1457 (flat-api n2) (`feature/flat-api/task-values`) | its `:api` / interface | this PR extends or names it | change that node's surface; fixes it needs go into this PR, never down |

## Draft PR contract

Commit 2: the rows P482, P484, P440, T70 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-ports-task-port.txt` (the touched crates' test targets plus `//tools/flat-dependencies:guard_test` and `:lines_test`). `guard_test` is then **red**, naming each deleted row's edge — the acceptance test this PR turns green.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** once #1457 (flat-api n2) is green
**Blocks:** p9, p15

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

- [x] The new targets of § Responsibility, each part with its `crates.json` row and a README first paragraph naming its class
- [x] Each caller in § Flat-dependency classification moved (production and tests), BUILD and Cargo deps switched
- [x] Ports injected by wiring; moved tests green in their new package
- [x] Rows deleted from `allowlist.json` and `MAY_STAY`; guard green
- [ ] Guide § Metrics / § Allowlist numbers updated

## Technical Changes

### State A (Current)

`tddy-lsp` spawns language servers through `TaskRegistry`, `TaskContext` and `IdleTimeoutTracker`; `tddy-lsp-executor`, `tddy-code-restructuring` and `tddy-zed-extensions` hold and pass the concrete registry. See the discovery companion for the items each caller uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; behaviour is unchanged.

### Delta

- `Tasks` and `TasksFactory` in `tddy-task/api`; `TaskRegistry` implements them.
- `tddy-task-handle` library and `tddy-task-contract` fake.
- `tddy-lsp` takes `Arc<dyn Tasks>`; its 13 test files use the fake.
- `tddy-lsp-executor`, `tddy-code-restructuring` (tests under `tests/harness/`), `tddy-zed-extensions` tests switch to the port and the fake; `tddy-daemon`, `tddy-sandbox-app` and `tddy-tools-cli` pass the registry.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit, green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-ports-task-port.txt` — green before and after (refactor).

## Testing Plan

Bazel only, scoped to this node's acceptance list plus the guard and lines tests; never `--all`. CI is the authority on the workspace. `rustfmt --check` on changed files before every push.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no behaviour change; the guard is the acceptance test.
- **Policy** (operator via the orchestrator, 2026-12-27): shared libraries are the `library` / `contract` classes only; `tddy-fs-contract` is the one shared Fs port.
- **Tranche-3 scope** (orchestrator GO 2026-12-27; decided by this streak): the 84 rows whose cut is ready now; the other 98 rows of the 11 targets go to tranche 4, reasons in the discovery companion.
- **Handle types are a library** (`TaskHandle`, `TaskChannel`, `TaskLog` hold mutexes): relies on the `IdleTimeoutTracker` precedent of flat-api n2; recorded because a library holding shared state is a judgement call.
- **The fake is a contract part**, not a library for tests (guard rule).
- **On flat-api n2 (#1457)**: it extends n2's task `:api`; fixes to n2 go up into this node, never down into n2.
- **The port lives in the contract; the `:api` re-exports it** (green-stage decision): a contract may not depend on an interface, so a fake implementing a trait declared in the `:api` was impossible without a new allowlist row. The `Tasks` / `TasksFactory` / `TaskBody` traits, the port's vocabulary and the fake live in `tddy-task/contract` — which owns the trait its fake implements, the `tddy-fs-contract` pattern — and the `:api` re-exports them at the paths this changeset named. Alternatives: the fake in the `:api` (an interface holds no behaviour) or a new row (forbidden).
- **The task keepers' constructors are public** (`TaskHandle::new` / `with_spec` / `set_running` / `set_terminal`, `TaskContext::new`): the registry and the fake both build and move handles, and the types left the crate that kept them private. A body only reads the status; the doc comments say so.
- **Guide § Metrics / § Allowlist numbers left alone** (orchestrator, 2026-12-28: no row totals or fan-in numbers in docs, the changeset or the PR body): `allowlist.json` and `MAY_STAY` are the source of truth; the Scope box stays open for the wrap stage to decide with the operator.
- **Local verification scoped per the operator's 2026-12-28 rule**: scoped Bazel builds of every touched package, the touched packages' own tests, `guard_test` + `lines_test` green, `rustfmt --check` on the changed files, `scripts/run-ci-script-checks.sh` exit 0. Lint and the broad caller runs are CI's.

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge
- [ ] Validate changes
- [ ] Wrap docs
