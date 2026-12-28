# Changeset: refactor(session-activity): give session-activity an api of its hook codec and leaf ports

**Date**: 2026-12-28
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 3
**Snapshot mode:** full
**PR**: `#1478` · **Branch**: `feature/flat-ports/activity-leaf` · **Title**: `refactor(session-activity): give session-activity an api of its hook codec and leaf ports (#flat-ports 8/16)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-28-flat-ports-activity-leaf-initial-discovery.md).

## Affected Packages

- `packages/tddy-session-activity` — deep_module
- `packages/tddy-cli-sessions` — deep_module
- `packages/tddy-demo-vm-service` — deep_module
- `packages/tddy-host-roster` — deep_module
- `packages/tddy-tools` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted; `crates.json` rows for new parts
- `bazel/acceptance/flat-ports-activity-leaf.txt` — this node's acceptance list

## Summary

Gives `tddy-session-activity` an `:api` of its hook codec and four small ports, and a library of its pure rules, and moves `tddy-cli-sessions`, `tddy-demo-vm-service`, `tddy-tools` and `tddy-host-roster` onto them. Cuts 4 allowlist row(s) ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour.

## Background

The allowlist only shrinks (§ Allowlist). Baseline (master with #1385): 540 rows; tranche 2 (`#flat-api`, #1456–#1464) cuts 89. Tranche 3, `#flat-ports`, cuts the rows whose cut is ready now: values and existing traits into `:api`s, and **ports** — a trait in the target's `:api`, the implementation injected by a wiring crate — with tests that need the real implementation moved to wiring test packages.

## Prerequisites

- [`2026-12-25-flat-dependencies-split-order.md`](../todo/2026-12-25-flat-dependencies-split-order.md) — ⚠ DURING: callers over 10,000 lines (`tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-agent-launch`, `tddy-session-activity`, `tddy-tool-engine`, `tddy-host-service`) get only parameter, type and `use` changes here; no net growth.

## Responsibility

- `packages/tddy-session-activity/api` — **new `:api`**: the hook request / decision codecs (over n1's protocol types), `ProcessProbe { alive, signal }`, `ActivityRelay`, `SessionLabels`, `NotificationPublisher`
- `packages/tddy-session-activity/rules` — **new library part**: `antigravity_guard` and the idle transitions
- Deleting the rows P64, P168, P379, P186 from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py`, and making the guard pass by cutting the edges — production and tests both (a row dies only when both are clean).

## Boundaries

- No behaviour change: tests keep their assertions; a test changes only its `use` paths, the targets it depends on, the fake it is given, or the package it lives in.
- No new allowlist row (a production edge turned test-only is a new `T` row, forbidden), no edge from a deep module to another's implementation, no `library` / `library_for_tests` depending on an interface or an implementation.
- A port is implemented by its owner and injected only by wiring (`tddy-daemon`, `tddy-coder-cli`, `tddy-tools-cli`, `tddy-sandbox-app`).

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P64` | `tddy-cli-sessions` (deep_module) | `tddy-session-activity` | 4,909 / 3,345 |
| `P168` | `tddy-demo-vm-service` (deep_module) | `tddy-session-activity` | 269 / 0 |
| `P379` | `tddy-tools` (deep_module) | `tddy-session-activity` | 6,819 / 7,986 |
| `P186` | `tddy-host-roster` (deep_module) | `tddy-session-activity` | 2,716 / 2,441 |

Edges this node **adds**: only to an `:api`, an interface, a contract, a library or a library for tests (rule 11), named per crate in its BUILD diff; **no allowlist row**.

## Placement

**Streak:** `#flat-ports` — p8 of 16
**Unit:** stack `activity` — position 1 of 1 (**p8**), on top of #1456 (flat-api n1)
**Base:** `feature/flat-api/service-interface`
**Snapshot mode:** full
**Why stacked:** it extends the `:api` that #1456 (flat-api n1) creates

## Dependencies

What each node this PR depends on delivers. These surfaces are **theirs**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| #1456 (flat-api n1) (`feature/flat-api/service-interface`) | its `:api` / interface | this PR extends or names it | change that node's surface; fixes it needs go into this PR, never down |

## Draft PR contract

Commit 2: the rows P64, P168, P379, P186 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-ports-activity-leaf.txt` (the touched crates' test targets plus `//tools/flat-dependencies:guard_test` and `:lines_test`). `guard_test` is then **red**, naming each deleted row's edge — the acceptance test this PR turns green.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** once #1456 (flat-api n1) is green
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
- [ ] Guide § Metrics / § Allowlist numbers updated — wrap-phase work; the no-row-counts rule bars before/after counts from this PR's docs and body (see `## Decisions`)

## Technical Changes

### State A (Current)

Four crates depend on the session-activity implementation for pid signalling, the activity relay, the hook codec and session labels. See the discovery companion for the items each caller uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; behaviour is unchanged.

### Delta

- `api` and `rules` parts; the implementation re-exports and implements them.
- `tddy-daemon` and `tddy-tools-cli` inject the ports.
- `tddy-host-roster`'s one test that needs the real bus moves to a wiring test package.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit, green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-ports-activity-leaf.txt` — green before and after (refactor).

## Testing Plan

Bazel only, scoped to this node's acceptance list plus the guard and lines tests; never `--all`. CI is the authority on the workspace. `rustfmt --check` on changed files before every push.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no behaviour change; the guard is the acceptance test.
- **Policy** (operator via the orchestrator, 2026-12-27): shared libraries are the `library` / `contract` classes only; `tddy-fs-contract` is the one shared Fs port.
- **Tranche-3 scope** (orchestrator GO 2026-12-27; decided by this streak): the 84 rows whose cut is ready now; the other 98 rows of the 11 targets go to tranche 4, reasons in the discovery companion.
- **On flat-api n1 (#1456)**: the codec names generated hook types from `tddy-service-interface`.
- **Kept for tranche 4**: P357 (needs the kernel's `SessionNotification`), P119, P331, P26, P303, P144.
- **`ProcessProbe` is two free functions in the api, not a trait** (green, this node): `is_pid_alive` and `signal_pid` are stateless `kill(2)` semantics with no session, disk or config state behind them; a port trait would have needed injection through a constructor that 300+ test call sites build through, or an unset default — a fallback. The changeset's `ProcessProbe { alive, signal }` wording names the two probes; the api's `process_probe` module carries them.
- **No `ActivityRelay` in the api** (green, this node): P168's `relay_agent_activity` has no caller outside the implementation (only a doc comment in `tddy-demo-vm-service`); the row's other item, `user_sessions_path::sessions_base_for_user`, was a re-export of the kernel's `user_paths`, so the caller re-points there and takes no session-activity edge at all.
- **`SessionLabels` is the existing port of `service/ports.rs`, moved to the api** (green, this node): the daemon's implementation of it was already injected into `ActivityPorts`; host-roster's owner resolution joins it, wired with the shared rule exactly as it read labels before (disk, no coding agents asked).
- **`NotificationPublisher` is generic over the payload** (green, this node): the notification type is the kernel's, and an interface may not name a deep module; a caller monomorphises at `SessionNotification` and the wiring links the bus behind the port, so the types unify.
- **The hook-status vocabulary moved to the `rules` part, `tddy-changeset` re-exports it** (green, this node): the api's `hook_request` needs it and an api may not name a deep module (`tddy-changeset`); as a library part its tests keep running in place, and `tddy-changeset`'s old paths keep resolving.
- **The hook codec's inline tests moved to `tests/hook_request_unit.rs` and `tests/hook_decision_unit.rs`** (green, this node): the api target declares no unit-test target, so the tests follow the code into the implementation crate's test suite, unchanged in assertions.
- **`session_owners` moved to the wiring-test package with the real-bus test** (green, this node): its label assertions name the shared rule's own behaviour, and the rule's implementation is the activity handling's — the same need class as the real bus. Its assertions are unchanged.
- **Caller tests and Bazel lint are left to CI** (orchestrator, 2026-12-28, disk at the hold line): locally, callers were checked with scoped `:all` builds and the touched core packages with their own tests; the node's acceptance list runs whole on CI.

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge
- [ ] Validate changes
- [ ] Wrap docs
