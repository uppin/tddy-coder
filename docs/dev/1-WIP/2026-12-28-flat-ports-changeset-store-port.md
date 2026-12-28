# Changeset: refactor(changeset): put session-record storage behind a port

**Date**: 2026-12-28
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 4
**Snapshot mode:** full
**PR**: `#1485` · **Branch**: `feature/flat-ports/changeset-store-port` · **Title**: `refactor(changeset): put session-record storage behind a port (#flat-ports 13/16)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-28-flat-ports-changeset-store-port-initial-discovery.md).

## Affected Packages

- `packages/tddy-changeset` — deep_module
- `packages/tddy-presenter` — deep_module
- `packages/tddy-session-actions` — deep_module
- `packages/tddy-session-worktree` — deep_module
- `packages/tddy-workflow-engine` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted; `crates.json` rows for new parts
- `bazel/acceptance/flat-ports-changeset-store-port.txt` — this node's acceptance list

## Summary

Puts the changeset's file storage behind a port and moves `tddy-presenter`, `tddy-session-actions`, `tddy-session-worktree` and `tddy-workflow-engine` onto it. Cuts 4 allowlist row(s) ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour.

## Background

The allowlist only shrinks (§ Allowlist). Baseline (master with #1385): 540 rows; tranche 2 (`#flat-api`, #1456–#1464) cuts 89. Tranche 3, `#flat-ports`, cuts the rows whose cut is ready now: values and existing traits into `:api`s, and **ports** — a trait in the target's `:api`, the implementation injected by a wiring crate — with tests that need the real implementation moved to wiring test packages.

## Prerequisites

- [`2026-12-25-flat-dependencies-split-order.md`](../todo/2026-12-25-flat-dependencies-split-order.md) — ⚠ DURING: callers over 10,000 lines (`tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-agent-launch`, `tddy-session-activity`, `tddy-tool-engine`, `tddy-host-service`) get only parameter, type and `use` changes here; no net growth.

## Responsibility

- Changeset `:api` gains `SessionStore { read_changeset, write_changeset_atomic, session_for_tag, write_metadata, read_stack }` and `SessionLifecycleBootstrap`
- Deleting the rows P216, P244, P340, P398 from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py`, and making the guard pass by cutting the edges — production and tests both (a row dies only when both are clean).

## Boundaries

- No behaviour change: tests keep their assertions; a test changes only its `use` paths, the targets it depends on, the fake it is given, or the package it lives in.
- No new allowlist row (a production edge turned test-only is a new `T` row, forbidden), no edge from a deep module to another's implementation, no `library` / `library_for_tests` depending on an interface or an implementation.
- A port is implemented by its owner and injected only by wiring (`tddy-daemon`, `tddy-coder-cli`, `tddy-tools-cli`, `tddy-sandbox-app`).

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P216` | `tddy-presenter` (deep_module) | `tddy-changeset` | 3,776 / 1,384 |
| `P244` | `tddy-session-actions` (deep_module) | `tddy-changeset` | 1,004 / 452 |
| `P340` | `tddy-session-worktree` (deep_module) | `tddy-changeset` | 1,185 / 2,751 |
| `P398` | `tddy-workflow-engine` (deep_module) | `tddy-changeset` | 1,454 / 1,198 |

Edges this node **adds**: only to an `:api`, an interface, a contract, a library or a library for tests (rule 11), named per crate in its BUILD diff; **no allowlist row**.

## Placement

**Streak:** `#flat-ports` — p13 of 16
**Unit:** stack `changeset` — position 2 of 2 (p5 · **p13**), on top of #1462 (flat-api n7, top of stack session-store-api)
**Base:** `feature/flat-ports/changeset-format`
**Snapshot mode:** full
**Why stacked:** it compiles against what p5 puts in the `:api`

## Dependencies

What each node this PR depends on delivers. These surfaces are **theirs**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| #1462 (flat-api n7, top of stack session-store-api) (`feature/flat-api/github-api`) | its `:api` / interface | this PR extends or names it | change that node's surface; fixes it needs go into this PR, never down |
| `p5` changeset-format (`feature/flat-ports/changeset-format`) | its `:api` additions — rows T1, T8, T30, T43, T49, T50, P203, P245 cut | this PR's code names them | change p5's api or re-add a row it cut |

## Draft PR contract

Commit 2: the rows P216, P244, P340, P398 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-ports-changeset-store-port.txt` (the touched crates' test targets plus `//tools/flat-dependencies:guard_test` and `:lines_test`). `guard_test` is then **red**, naming each deleted row's edge — the acceptance test this PR turns green.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** once #1462 (flat-api n7, top of stack session-store-api), p5 is green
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

- [x] The new targets of § Responsibility, each part with its `crates.json` row and a README first paragraph naming its class (green: the store is a new module of the existing `:api` — `api/store.rs` — not a new part, so no `crates.json` row and no README; the `:api` target takes no row and the guard classes it; see `## Decisions & Trade-offs`)
- [x] Each caller in § Flat-dependency classification moved (production and tests), BUILD and Cargo deps switched
- [x] Ports injected by wiring; moved tests green in their new package (green: the store travels the `Fs` port wiring already injects — no new injection point; the three merge tests moved to `tddy-changeset`'s suite and pass there)
- [x] Rows deleted from `allowlist.json` and `MAY_STAY`; guard green
- [ ] Guide § Metrics / § Allowlist numbers updated

## Technical Changes

### State A (Current)

Four crates read and write changesets and session metadata through the implementation. See the discovery companion for the items each caller uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; behaviour is unchanged.

### Delta

- `tddy-changeset` implements the port over the `Fs` port; wiring injects it.
- Tests use the fixtures library from n5.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit, green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-ports-changeset-store-port.txt` — green before and after (refactor).

## Testing Plan

Bazel only, scoped to this node's acceptance list plus the guard and lines tests; never `--all`. CI is the authority on the workspace. `rustfmt --check` on changed files before every push.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no behaviour change; the guard is the acceptance test.
- **Policy** (operator via the orchestrator, 2026-12-27): shared libraries are the `library` / `contract` classes only; `tddy-fs-contract` is the one shared Fs port.
- **Tranche-3 scope** (orchestrator GO 2026-12-27; decided by this streak): the 84 rows whose cut is ready now; the other 98 rows of the 11 targets go to tranche 4, reasons in the discovery companion.
- **`tddy-core`'s re-export (P92) is not cut here**: it goes once the facade's callers do (tranche 4).

### Green (this stage)

- **`SessionStore` is the `:api`'s `store` module, not a trait**: the store's surface — the changeset.yaml reads and writes (`read_changeset_on`, `write_changeset_on`, `write_changeset_atomic_on`, `ensure_changeset_recipe_on`), the stack a session owns (`read_session_stack`, `update_stack_atomic`, `link_work_item_to_session`, `resolve_stack_node_branch`, `read_stack_with_resolved_branches`, `sync_stack_node_from_child`), the session-directory creators, the `WorkQueueGraph` trait and the `SessionLifecycleBootstrap` trait — lives in `tddy_changeset_api::api::store`, every disk reach through the `Fs` port and every error the store interface's `WorkflowError`, exactly the shape the `.session.yaml` codec half took in p5. The trait-object port (a `SessionStore` trait implemented by `tddy-changeset` over `Fs`, injected by wiring) is not deliverable here: the four callers' tests would need a fake of the trait, and no row may hold that edge — a `library_for_tests` may not name an interface, a `contract` may not depend on one, and only wiring-class packages may implement the trait — while the contract's acceptance list keeps every test in its crate. The free functions travel the `Fs` port wiring already injects, so no signature changes and no new injection point anywhere. Alternatives considered: trait + moved test packages (redraws the contract's acceptance list), trait + fixtures fake (forbidden edge), trait wired only by callers that also hold the `Fs` for other uses (no cut). `SessionLifecycleBootstrap` moves as planned (T): the existing trait into the `:api`, its production default `UnifiedSessionTreeBootstrap` staying in the implementation for wiring to construct.
- **`get_session_for_tag` and `update_state` become the format library's model functions** (`tddy-changeset-format::changeset`): pure over the record values, error-free, so a library may hold them; the callers reach them through the `:api`'s re-export of the format module.
- **`validate_workflow_branch_intent` moves to a `branch_worktree_intent` module of the format library** (it was in p5's Responsibility for the `:api`): pure validation over the record values. The plan resolution and the graph-context merge, which name the graph, stay in the implementation.
- **`WorkQueueGraph`'s implementation moved with the trait** into the `:api`'s store: a crate owning neither trait nor type (`tddy-changeset` after the move) cannot implement one for the other (E0117). The implementation crate re-exports every moved item at the old module path, so `tddy-core` and the wiring crates are unchanged.
- **The three tests whose subject is `merge_persisted_workflow_into_context`** (`branch_worktree_intent_red`, `changeset_demo_workflow_acceptance`, `post_workflow_pr_elicitation_merge_red`) **move to `tddy-changeset`'s test suite**: they exercise only that function, the store and the graph `Context`, never the engine, and the function stays in the implementation — it names the graph, which an `:api` may not depend on. The files `git mv`, `use` lines only (the engine's `Context` re-export becomes `tddy_graph`'s); no assertion changes; the acceptance list follows them.

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge
- [ ] Validate changes
- [ ] Wrap docs
