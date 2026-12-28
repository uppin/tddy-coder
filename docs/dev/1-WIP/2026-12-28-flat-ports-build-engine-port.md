# Changeset: refactor(build): put the build engine behind a port

**Date**: 2026-12-28
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 4
**Snapshot mode:** full
**PR**: _(pass 2)_ · **Branch**: `feature/flat-ports/build-engine-port` · **Title**: `refactor(build): put the build engine behind a port (#flat-ports 12/16)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-28-flat-ports-build-engine-port-initial-discovery.md).

## Affected Packages

- `packages/tddy-build` — deep_module
- `packages/tddy-bsp` — deep_module
- `packages/tddy-coder` — deep_module
- `packages/tddy-daemon-sandbox` — deep_module
- `packages/tddy-lsp-executor` — deep_module
- `packages/tddy-vm` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted; `crates.json` rows for new parts
- `bazel/acceptance/flat-ports-build-engine-port.txt` — this node's acceptance list

## Summary

Puts the build engine behind a port and moves `tddy-bsp`, `tddy-coder`, `tddy-daemon-sandbox`, `tddy-lsp-executor` and `tddy-vm` onto it. Cuts 5 allowlist row(s) ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour.

## Background

The allowlist only shrinks (§ Allowlist). Baseline (master with #1385): 540 rows; tranche 2 (`#flat-api`, #1456–#1464) cuts 89. Tranche 3, `#flat-ports`, cuts the rows whose cut is ready now: values and existing traits into `:api`s, and **ports** — a trait in the target's `:api`, the implementation injected by a wiring crate — with tests that need the real implementation moved to wiring test packages.

## Prerequisites

- [`2026-12-25-flat-dependencies-split-order.md`](../todo/2026-12-25-flat-dependencies-split-order.md) — ⚠ DURING: callers over 10,000 lines (`tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-agent-launch`, `tddy-session-activity`, `tddy-tool-engine`, `tddy-host-service`) get only parameter, type and `use` changes here; no net growth.

## Responsibility

- Build `:api` gains `BuildEngine { list, discover, lower, build }`, `BuildTargetLister`, and `ActionSandbox` / `ActionOutcome` (naming the actions `:api` of flat-api n5)
- Deleting the rows P44, P70, P154, P205, P386 from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py`, and making the guard pass by cutting the edges — production and tests both (a row dies only when both are clean).

## Boundaries

- No behaviour change: tests keep their assertions; a test changes only its `use` paths, the targets it depends on, the fake it is given, or the package it lives in.
- No new allowlist row (a production edge turned test-only is a new `T` row, forbidden), no edge from a deep module to another's implementation, no `library` / `library_for_tests` depending on an interface or an implementation.
- A port is implemented by its owner and injected only by wiring (`tddy-daemon`, `tddy-coder-cli`, `tddy-tools-cli`, `tddy-sandbox-app`).

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P44` | `tddy-bsp` (deep_module) | `tddy-build` | 738 / 489 |
| `P70` | `tddy-coder` (deep_module) | `tddy-build` | 6,626 / 9,235 |
| `P154` | `tddy-daemon-sandbox` (deep_module) | `tddy-build` | 4,789 / 4,303 |
| `P205` | `tddy-lsp-executor` (deep_module) | `tddy-build` | 1,031 / 1,981 |
| `P386` | `tddy-vm` (deep_module) | `tddy-build` | 5,564 / 5,035 |

Edges this node **adds**: only to an `:api`, an interface, a contract, a library or a library for tests (rule 11), named per crate in its BUILD diff; **no allowlist row**.

## Placement

**Streak:** `#flat-ports` — p12 of 16
**Unit:** stack `build` — position 2 of 2 (p4 · **p12**), on top of #1460 (flat-api n5)
**Base:** `feature/flat-ports/build-contract`
**Snapshot mode:** full
**Why stacked:** it compiles against what p4 puts in the `:api`

## Dependencies

What each node this PR depends on delivers. These surfaces are **theirs**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| #1460 (flat-api n5) (`feature/flat-api/actions-api`) | its `:api` / interface | this PR extends or names it | change that node's surface; fixes it needs go into this PR, never down |
| `p4` build-contract (`feature/flat-ports/build-contract`) | its `:api` additions — rows P54, P55, P56, P57, P58 cut | this PR's code names them | change p4's api or re-add a row it cut |

## Draft PR contract

Commit 2: the rows P44, P70, P154, P205, P386 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-ports-build-engine-port.txt` (the touched crates' test targets plus `//tools/flat-dependencies:guard_test` and `:lines_test`). `guard_test` is then **red**, naming each deleted row's edge — the acceptance test this PR turns green.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** once #1460 (flat-api n5), p4 is green
**Blocks:** nothing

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

- [ ] The new targets of § Responsibility, each part with its `crates.json` row and a README first paragraph naming its class
- [ ] Each caller in § Flat-dependency classification moved (production and tests), BUILD and Cargo deps switched
- [ ] Ports injected by wiring; moved tests green in their new package
- [ ] Rows deleted from `allowlist.json` and `MAY_STAY`; guard green
- [ ] Guide § Metrics / § Allowlist numbers updated

## Technical Changes

### State A (Current)

Five crates drive the build engine directly. See the discovery companion for the items each caller uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; behaviour is unchanged.

### Delta

- `tddy-build` implements the ports; `tddy-daemon`, `tddy-coder-cli` and the vm wiring inject them.
- `tddy-coder`'s `build_executor.rs` registration moves to `tddy-coder-cli`.
- `hermetic_build_action_acceptance.rs` moves to a wiring test package.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit, green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-ports-build-engine-port.txt` — green before and after (refactor).

## Testing Plan

Bazel only, scoped to this node's acceptance list plus the guard and lines tests; never `--all`. CI is the authority on the workspace. `rustfmt --check` on changed files before every push.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no behaviour change; the guard is the acceptance test.
- **Policy** (operator via the orchestrator, 2026-12-27): shared libraries are the `library` / `contract` classes only; `tddy-fs-contract` is the one shared Fs port.
- **Tranche-3 scope** (orchestrator GO 2026-12-27; decided by this streak): the 84 rows whose cut is ready now; the other 98 rows of the 11 targets go to tranche 4, reasons in the discovery companion.


## TODO

- [x] Record initial discovery
- [x] Create changeset
- [ ] Create failing acceptance tests (rows deleted; guard red)
- [ ] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [ ] TDD Green — cut every edge
- [ ] Validate changes
- [ ] Wrap docs
