# Changeset: refactor(discovery): give tddy-discovery an api of its agent and subagent vocabulary

**Date**: 2026-12-28
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 4
**Snapshot mode:** full
**PR**: `#1476` · **Branch**: `feature/flat-ports/discovery-vocabulary` · **Title**: `refactor(discovery): give tddy-discovery an api of its agent and subagent vocabulary (#flat-ports 6/16)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-28-flat-ports-discovery-vocabulary-initial-discovery.md).

## Affected Packages

- `packages/tddy-discovery` — deep_module
- `packages/tddy-daemon-kernel` — deep_module
- `packages/tddy-sandbox-runner` — deep_module
- `packages/tddy-session-activity` — deep_module
- `packages/tddy-session-lifecycle` — deep_module
- `packages/tddy-session-split` — deep_module
- `packages/tddy-spawn` — deep_module
- `packages/tddy-tool-engine` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted; `crates.json` rows for new parts
- `bazel/acceptance/flat-ports-discovery-vocabulary.txt` — this node's acceptance list

## Summary

Gives `tddy-discovery` an `:api` of its agent and subagent vocabulary and existing session traits, with the two small `:api`s it names, and moves the seven callers that need only those onto them. Also deletes the stale `tddy-sandbox-runner` → `tddy-discovery` dependency (only a comment mentions it). Cuts 7 allowlist row(s) ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour.

## Background

The allowlist only shrinks (§ Allowlist). Baseline (master with #1385): 540 rows; tranche 2 (`#flat-api`, #1456–#1464) cuts 89. Tranche 3, `#flat-ports`, cuts the rows whose cut is ready now: values and existing traits into `:api`s, and **ports** — a trait in the target's `:api`, the implementation injected by a wiring crate — with tests that need the real implementation moved to wiring test packages.

## Prerequisites

- [`2026-12-25-flat-dependencies-split-order.md`](../todo/2026-12-25-flat-dependencies-split-order.md) — ⚠ DURING: callers over 10,000 lines (`tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-agent-launch`, `tddy-session-activity`, `tddy-tool-engine`, `tddy-host-service`) get only parameter, type and `use` changes here; no net growth.

## Responsibility

- `packages/tddy-discovery/api` — **new `:api`**: agent definitions and harness profiles (types and parsing of text already read), the OpenAI wire types, the subagent permission / turn / yield / result / replacement / tool-argument values, `StopReason`, `PromptOutcome`, `SubagentError`, `CodebaseAccess`, `WarmupOptions`, `normalize_replaced_tools`, and the `SubagentSession`, `TurnCancelling`, `PermissionAnswering` traits
- `packages/tddy-discovery/roster-seed` — **new library part**: the roster seed codec, generic over `prost::Message`
- `packages/tddy-agent-backend/api` (`AcpUpdate`) and `packages/tddy-subagent-worktree/api` (sync / reset types) — the two small `:api`s the discovery `:api` needs
- Deleting the rows P107, P231, P250, P292, P323, P367, T38 from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py`, and making the guard pass by cutting the edges — production and tests both (a row dies only when both are clean).

## Boundaries

- No behaviour change: tests keep their assertions; a test changes only its `use` paths, the targets it depends on, the fake it is given, or the package it lives in.
- No new allowlist row (a production edge turned test-only is a new `T` row, forbidden), no edge from a deep module to another's implementation, no `library` / `library_for_tests` depending on an interface or an implementation.
- A port is implemented by its owner and injected only by wiring (`tddy-daemon`, `tddy-coder-cli`, `tddy-tools-cli`, `tddy-sandbox-app`).

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P107` | `tddy-daemon-kernel` (deep_module) | `tddy-discovery` | 5,628 / 4,029 |
| `P231` | `tddy-sandbox-runner` (deep_module) | `tddy-discovery` | 2,822 / 1,953 |
| `P250` | `tddy-session-activity` (deep_module) | `tddy-discovery` | 11,626 / 15,764 |
| `P292` | `tddy-session-lifecycle` (deep_module) | `tddy-discovery` | 19,347 / 53,184 |
| `P323` | `tddy-session-split` (deep_module) | `tddy-discovery` | 4,139 / 2,402 |
| `P367` | `tddy-tool-engine` (deep_module) | `tddy-discovery` | 11,842 / 10,696 |
| `T38` | `tddy-spawn` (deep_module) | `tddy-discovery` | 4,191 / 2,720 |

Edges this node **adds**: only to an `:api`, an interface, a contract, a library or a library for tests (rule 11), named per crate in its BUILD diff; **no allowlist row**.

## Placement

**Streak:** `#flat-ports` — p6 of 16
**Unit:** stack `discovery` — position 1 of 2 (**p6** · p14)
**Base:** `master`
**Snapshot mode:** full
**Why stacked:** its values are what the nodes above it consume

## Dependencies

What each node this PR depends on delivers. These surfaces are **theirs**; implementing one here collides with the PR that owns it.

None: this node depends on no other node.

## Draft PR contract

Commit 2: the rows P107, P231, P250, P292, P323, P367, T38 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-ports-discovery-vocabulary.txt` (the touched crates' test targets plus `//tools/flat-dependencies:guard_test` and `:lines_test`). `guard_test` is then **red**, naming each deleted row's edge — the acceptance test this PR turns green.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes
**Blocks:** p14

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
- [x] Ports injected by wiring; moved tests green in their new package — this node moves no tests and injects no port (vocabulary only); the moved vocabulary's suites pass in their existing package
- [x] Rows deleted from `allowlist.json` and `MAY_STAY`; guard green
- [ ] Guide § Metrics / § Allowlist numbers updated — superseded by the orchestrator's no-row-counts rule (2026-12-28): the allowlist and `MAY_STAY` are the source of truth; recorded in the PR's `## Decisions`

## Technical Changes

### State A (Current)

Seven crates depend on the discovery implementation for its definitions, permission values and session traits. See the discovery companion for the items each caller uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; behaviour is unchanged.

### Delta

- Three `:api`s and one library part; the implementations re-export them.
- The allowlist-mapping helper moves into the kernel (P107).
- P231: the dependency is deleted from `tddy-sandbox-runner`'s BUILD and Cargo files.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit, green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-ports-discovery-vocabulary.txt` — green before and after (refactor).

## Testing Plan

Bazel only, scoped to this node's acceptance list plus the guard and lines tests; never `--all`. CI is the authority on the workspace. `rustfmt --check` on changed files before every push.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no behaviour change; the guard is the acceptance test.
- **Policy** (operator via the orchestrator, 2026-12-27): shared libraries are the `library` / `contract` classes only; `tddy-fs-contract` is the one shared Fs port.
- **Tranche-3 scope** (orchestrator GO 2026-12-27; decided by this streak): the 84 rows whose cut is ready now; the other 98 rows of the 11 targets go to tranche 4, reasons in the discovery companion.
- **Two prerequisite `:api`s inside this node** rather than a node with no rows (a node must cut rows).

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge
- [ ] Validate changes
- [ ] Wrap docs
