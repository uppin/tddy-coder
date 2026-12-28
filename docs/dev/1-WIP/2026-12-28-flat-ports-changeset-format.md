# Changeset: refactor(changeset): give tddy-changeset an api, a format library and fixtures for tests

**Date**: 2026-12-28
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 3
**Snapshot mode:** full
**PR**: `#1475` · **Branch**: `feature/flat-ports/changeset-format` · **Title**: `refactor(changeset): give tddy-changeset an api, a format library and fixtures for tests (#flat-ports 5/16)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-28-flat-ports-changeset-format-initial-discovery.md).

## Affected Packages

- `packages/tddy-changeset` — deep_module
- `packages/tddy-agent-launch` — deep_module
- `packages/tddy-daemon-rpc` — deep_module
- `packages/tddy-livekit` — deep_module
- `packages/tddy-session-activity` — deep_module
- `packages/tddy-session-lifecycle` — deep_module
- `packages/tddy-tool-engine` — deep_module
- `packages/tddy-work-queue` — deep_module
- `packages/tddy-workflow-recipes` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted; `crates.json` rows for new parts
- `bazel/acceptance/flat-ports-changeset-format.txt` — this node's acceptance list

## Summary

Gives `tddy-changeset` an `:api` of its session-record values, a library for its codecs and a library for tests for its fixtures, and moves the eight callers that need only those onto them. Cuts 8 allowlist row(s) ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour.

## Background

The allowlist only shrinks (§ Allowlist). Baseline (master with #1385): 540 rows; tranche 2 (`#flat-api`, #1456–#1464) cuts 89. Tranche 3, `#flat-ports`, cuts the rows whose cut is ready now: values and existing traits into `:api`s, and **ports** — a trait in the target's `:api`, the implementation injected by a wiring crate — with tests that need the real implementation moved to wiring test packages.

## Prerequisites

- [`2026-12-25-flat-dependencies-split-order.md`](../todo/2026-12-25-flat-dependencies-split-order.md) — ⚠ DURING: callers over 10,000 lines (`tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-agent-launch`, `tddy-session-activity`, `tddy-tool-engine`, `tddy-host-service`) get only parameter, type and `use` changes here; no net growth.

## Responsibility

- `packages/tddy-changeset/api` — **new `:api`**: the changeset and work-queue models, agent-activity record types, `activity_notice`, `PendingQuestion`, participant metadata, tab-roster types, the session path layout, branch-intent validation
- `packages/tddy-changeset/format` — **new library part** `tddy-changeset-format`: encode, parse, path helpers (no I/O)
- `packages/tddy-changeset/fixtures` — **new library for tests** `tddy-changeset-fixtures`: the work-queue and metadata fixtures, writing through the `Fs` port
- Deleting the rows T1, T8, T30, T43, T49, T50, P203, P245 from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py`, and making the guard pass by cutting the edges — production and tests both (a row dies only when both are clean).

## Boundaries

- No behaviour change: tests keep their assertions; a test changes only its `use` paths, the targets it depends on, the fake it is given, or the package it lives in.
- No new allowlist row (a production edge turned test-only is a new `T` row, forbidden), no edge from a deep module to another's implementation, no `library` / `library_for_tests` depending on an interface or an implementation.
- A port is implemented by its owner and injected only by wiring (`tddy-daemon`, `tddy-coder-cli`, `tddy-tools-cli`, `tddy-sandbox-app`).

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `T1` | `tddy-agent-launch` (deep_module) | `tddy-changeset` | 35,830 / 20,897 |
| `T8` | `tddy-daemon-rpc` (deep_module) | `tddy-changeset` | 25,313 / 48,006 |
| `T30` | `tddy-session-lifecycle` (deep_module) | `tddy-changeset` | 19,347 / 53,184 |
| `T43` | `tddy-tool-engine` (deep_module) | `tddy-changeset` | 11,842 / 10,696 |
| `T49` | `tddy-work-queue` (deep_module) | `tddy-changeset` | 5,452 / 5,153 |
| `T50` | `tddy-workflow-recipes` (deep_module) | `tddy-changeset` | 8,723 / 8,182 |
| `P203` | `tddy-livekit` (deep_module) | `tddy-changeset` | 2,215 / 960 |
| `P245` | `tddy-session-activity` (deep_module) | `tddy-changeset` | 11,626 / 15,764 |

Edges this node **adds**: only to an `:api`, an interface, a contract, a library or a library for tests (rule 11), named per crate in its BUILD diff; **no allowlist row**.

## Placement

**Streak:** `#flat-ports` — p5 of 16
**Unit:** stack `changeset` — position 1 of 2 (**p5** · p13), on top of #1462 (flat-api n7, top of stack session-store-api)
**Base:** `feature/flat-api/github-api`
**Snapshot mode:** full
**Why stacked:** it extends the `:api` that #1462 (flat-api n7, top of stack session-store-api) creates

## Dependencies

What each node this PR depends on delivers. These surfaces are **theirs**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| #1462 (flat-api n7, top of stack session-store-api) (`feature/flat-api/github-api`) | its `:api` / interface | this PR extends or names it | change that node's surface; fixes it needs go into this PR, never down |

## Draft PR contract

Commit 2: the rows T1, T8, T30, T43, T49, T50, P203, P245 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-ports-changeset-format.txt` (the touched crates' test targets plus `//tools/flat-dependencies:guard_test` and `:lines_test`). `guard_test` is then **red**, naming each deleted row's edge — the acceptance test this PR turns green.

## Green wave

**Wave:** 1 of 3
**Greenable independently:** once #1462 (flat-api n7, top of stack session-store-api) is green
**Blocks:** p13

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

- [x] The new targets of § Responsibility, each part with its `crates.json` row and a README first paragraph naming its class (`api/` takes no row: the guard classes a target named `api`; `format` and `fixtures` have theirs)
- [x] Each caller in § Flat-dependency classification moved (production and tests), BUILD and Cargo deps switched
- [x] Ports injected by wiring; moved tests green in their new package
- [x] Rows deleted from `allowlist.json` and `MAY_STAY`; guard green
- [ ] Guide § Metrics / § Allowlist numbers updated

## Technical Changes

### State A (Current)

Eight crates depend on `tddy-changeset` for its record types, `merge_participant_metadata_json`, or its test fixtures. See the discovery companion for the items each caller uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; behaviour is unchanged.

### Delta

- `api`, `format` and `fixtures` parts; `tddy-changeset` re-exports them.
- `merge_participant_metadata_json` moves to `format`.
- The callers (six of them through tests) switch deps and paths.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit, green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-ports-changeset-format.txt` — green before and after (refactor).

## Testing Plan

Bazel only, scoped to this node's acceptance list plus the guard and lines tests; never `--all`. CI is the authority on the workspace. `rustfmt --check` on changed files before every push.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no behaviour change; the guard is the acceptance test.
- **Policy** (operator via the orchestrator, 2026-12-27): shared libraries are the `library` / `contract` classes only; `tddy-fs-contract` is the one shared Fs port.
- **Tranche-3 scope** (orchestrator GO 2026-12-27; decided by this streak): the 84 rows whose cut is ready now; the other 98 rows of the 11 targets go to tranche 4, reasons in the discovery companion.
- **`WorkflowError` stays in the session-store `:api`** (flat-api n4), not moved into `tddy-workflow`: n7 already depends on it there.
- **On flat-api n7 (#1462)**: the stack session-store-api continues with this node; its api names session-store errors.
- **The `tddy-graph` context merge stays** in the implementation.
- **Green (this stage)**: the record values, their codecs and the on-disk work-queue store live in the `format` library, and the `:api` re-exports them — as planned (api holds the models, format is no-I/O codecs) the guard cannot pass: the fixtures part is a library for tests, and a library for tests may depend on libraries and contracts only, never the interface, while every fixture takes `Changeset`, `WorkQueue`, `SessionMetadata` or the work-queue store. The api keeps the guide's interface surface — the `.session.yaml` port I/O that reports the store interface's `WorkflowError`. The store's I/O in a `library` is the one guide-row deviation, named in the `crates.json` note. Alternatives: fixtures on the `:api` (no row may hold that edge), fixtures re-writing the layouts (duplicate serializers), the models as implementation methods (fixtures could not name them).
- **Green**: `WorkQueue::topo_order` and `base_ref_for_spawn` become the implementation's `WorkQueueGraph` trait — they return the store interface's `WorkflowError`, which the format library may not name, and a library type's inherent methods are only its own crate's. Callers add one `use` line; `display_order` (pure) stays a method over the error-free Kahn sort the trait shares.
- **Green**: the fixtures' layout writes go through the port directly — `seed_session_stack`/`stack_on_disk`/`queue_id_of` over the format library's `SessionWorkQueues`, the initial `.session.yaml`/`changeset.yaml` writes through the shared `SessionMetadata::initial_tool` constructor and the same `serde_yaml` + `fs.write_atomic` calls the store's writers make. Identical bytes for the same inputs; the error mapping the implementation's wrappers do is dropped inside fixtures (they `.expect()`); test assertions unchanged.
- **Green**: `repo_root_for_session` stays in the implementation (it reads `changeset.yaml` through the implementation's `read_changeset_on`); the other five `.session.yaml` I/O functions moved to the `:api` as the record's codec half.
- **Green**: the `test-support` feature is gone from `tddy-changeset`'s manifest — the fixtures crate replaces it; every crate that turned the feature on dev-deps `tddy-changeset-fixtures`.

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge
- [ ] Validate changes
- [ ] Wrap docs
