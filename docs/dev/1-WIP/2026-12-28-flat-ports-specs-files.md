# Changeset: refactor(coding-agent-specs): move the embedded spec files and tool-name lists into a library

**Date**: 2026-12-28
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 2
**Snapshot mode:** full
**PR**: `#1477` · **Branch**: `feature/flat-ports/specs-files` · **Title**: `refactor(coding-agent-specs): move the embedded spec files and tool-name lists into a library (#flat-ports 7/16)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-28-flat-ports-specs-files-initial-discovery.md).

## Affected Packages

- `packages/tddy-coding-agent-specs` — deep_module
- `packages/tddy-daemon-sandbox` — deep_module
- `packages/tddy-supervisor` — deep_module
- `packages/tddy-tools` — deep_module
- `packages/tddy-usage` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted; `crates.json` rows for new parts
- `bazel/acceptance/flat-ports-specs-files.txt` — this node's acceptance list

## Summary

Moves the coding-agent specs' embedded YAML and tool-name lists into a library part, and moves the four test-only callers onto it. Cuts 4 allowlist row(s) ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour.

## Background

The allowlist only shrinks (§ Allowlist). Baseline (master with #1385): 540 rows; tranche 2 (`#flat-api`, #1456–#1464) cuts 89. Tranche 3, `#flat-ports`, cuts the rows whose cut is ready now: values and existing traits into `:api`s, and **ports** — a trait in the target's `:api`, the implementation injected by a wiring crate — with tests that need the real implementation moved to wiring test packages.

## Prerequisites

- [`2026-12-25-flat-dependencies-split-order.md`](../todo/2026-12-25-flat-dependencies-split-order.md) — ⚠ DURING: callers over 10,000 lines (`tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-agent-launch`, `tddy-session-activity`, `tddy-tool-engine`, `tddy-host-service`) get only parameter, type and `use` changes here; no net growth.

## Responsibility

- `packages/tddy-coding-agent-specs/files` — **new library part** `tddy-coding-agent-specs-files`: the embedded `*_SPEC_YAML` text, `AGENT_ENV_BASE_YAML`, the `:specs` filegroup, and `workspace_exec_tool_names`
- Deleting the rows T14, T39, T47, T74 from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py`, and making the guard pass by cutting the edges — production and tests both (a row dies only when both are clean).

## Boundaries

- No behaviour change: tests keep their assertions; a test changes only its `use` paths, the targets it depends on, the fake it is given, or the package it lives in.
- No new allowlist row (a production edge turned test-only is a new `T` row, forbidden), no edge from a deep module to another's implementation, no `library` / `library_for_tests` depending on an interface or an implementation.
- A port is implemented by its owner and injected only by wiring (`tddy-daemon`, `tddy-coder-cli`, `tddy-tools-cli`, `tddy-sandbox-app`).

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `T14` | `tddy-daemon-sandbox` (deep_module) | `tddy-coding-agent-specs` | 4,789 / 4,303 |
| `T39` | `tddy-supervisor` (deep_module) | `tddy-coding-agent-specs` | 6,276 / 6,601 |
| `T47` | `tddy-tools` (deep_module) | `tddy-coding-agent-specs` | 6,819 / 7,986 |
| `T74` | `tddy-usage` (deep_module) | `tddy-coding-agent-specs` | 1,581 / 1,368 |

Edges this node **adds**: only to an `:api`, an interface, a contract, a library or a library for tests (rule 11), named per crate in its BUILD diff; **no allowlist row**.

## Placement

**Streak:** `#flat-ports` — p7 of 16
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full
**Why standalone:** depends on no node of either streak, and nothing depends on it.

## Dependencies

What each node this PR depends on delivers. These surfaces are **theirs**; implementing one here collides with the PR that owns it.

None: this node depends on no other node.

## Draft PR contract

Commit 2: the rows T14, T39, T47, T74 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-ports-specs-files.txt` (the touched crates' test targets plus `//tools/flat-dependencies:guard_test` and `:lines_test`). `guard_test` is then **red**, naming each deleted row's edge — the acceptance test this PR turns green.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** yes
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

- [x] The new targets of § Responsibility, each part with its `crates.json` row and a README first paragraph naming its class
- [x] Each caller in § Flat-dependency classification moved (production and tests), BUILD and Cargo deps switched
- [x] Ports injected by wiring; moved tests green in their new package
- [x] Rows deleted from `allowlist.json` and `MAY_STAY`; guard green
- [ ] Guide § Metrics / § Allowlist numbers updated (superseded — see `## Decisions & Trade-offs`)

## Technical Changes

### State A (Current)

Four crates use the specs crate only in tests, for its YAML data or `workspace_exec_tool_names`. See the discovery companion for the items each caller uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; behaviour is unchanged.

### Delta

- `tddy-coding-agent-specs/files` library with the YAML and lists; the crate re-exports it.
- T14, T39, T47, T74: test deps and test data switched to the library.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit, green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-ports-specs-files.txt` — green before and after (refactor).

## Testing Plan

Bazel only, scoped to this node's acceptance list plus the guard and lines tests; never `--all`. CI is the authority on the workspace. `rustfmt --check` on changed files before every push.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no behaviour change; the guard is the acceptance test.
- **Policy** (operator via the orchestrator, 2026-12-27): shared libraries are the `library` / `contract` classes only; `tddy-fs-contract` is the one shared Fs port.
- **Tranche-3 scope** (orchestrator GO 2026-12-27; decided by this streak): the 84 rows whose cut is ready now; the other 98 rows of the 11 targets go to tranche 4, reasons in the discovery companion.
- **Kept for tranche 4**: P9, P76, P88, P126, P246, P258, P284, P318, P352, P364 — the spec codec embeds actions, agent-backend and usage types.
- **The `:specs` filegroup moved with the YAML** (green run, 2026-12-28): its two consumers beyond the four rows — `tddy-e2e/install-config` and `tddy-session-lifecycle`'s `launcher_names_no_agent` — read the part's filegroup now, replacing their edges to the deep crate with legal deep/wiring → library edges. No allowlist row touched beyond the four.
- **Reported spec paths unchanged** (green run): `builtin_specs`' origins and `AGENT_ENV_BASE_EMBEDDED_PATH` keep the literal `packages/tddy-coding-agent-specs/specs/…` strings, so every reported origin is byte-identical to before; `session-tools/tddy-coder.yaml` stays in the spec crate (it is not in the `:specs` filegroup and no cut row touches it).
- **Guide § Metrics numbers left at the 2026-12-25 baseline** (green run): the orchestrator's no-row-counts rule (2026-12-28) forbids writing row totals into docs, so the Scope line above is superseded; cut rows are named by id only.

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge
- [ ] Validate changes
- [ ] Wrap docs
