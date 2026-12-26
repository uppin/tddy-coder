# Changeset: refactor(metrics,automations): reach metrics and automations through their APIs and cut six edges

**Date**: 2026-12-25
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 4 — 6 crate(s), 6 allowlist row(s) cut, a new contract part + constructor/port threading across crate boundaries
**Snapshot mode:** full
**PR**: [#1375](https://github.com/uppin/tddy-coder/pull/1375) · **Branch**: `feature/flat-deps/metrics-automations-contract` · **Title**: `refactor(metrics,automations): reach metrics and automations through their APIs and cut six edges (#flat-deps 5/15)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-25-flat-deps-metrics-automations-contract-initial-discovery.md).

## Affected Packages

- `packages/tddy-agent-launch` — deep_module
- `packages/tddy-automations` — deep_module
- `packages/tddy-daemon-kernel` — deep_module
- `packages/tddy-daemon-livekit` — deep_module
- `packages/tddy-metrics` — deep_module
- `packages/tddy-metrics-store` — deep_module
- `packages/tddy-process-capture` — deep_module
- `packages/tddy-tool-engine` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted
- `bazel/acceptance/flat-deps-metrics-automations-contract.txt` — this node's acceptance list

## Summary

Cuts 6 deep → deep edge(s) of the flat-dependency allowlist ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour. `tddy-metrics-store`, `tddy-process-capture`, `tddy-daemon-kernel`, `tddy-daemon-livekit`, `tddy-agent-launch` depend on `//packages/tddy-metrics/api`; `tddy-tool-engine` on `//packages/tddy-automations/api`; implementations passed in by the wiring nodes. `tddy-session-lifecycle` (P529, P281) and `tddy-daemon-rpc` (P124) wait for `#1343`/`#1345`.

## Background

The allowlist only shrinks (§ Allowlist). Baseline 2026-12-25: 661 rows (592 `P`, 69 `T`), 546 visible to the guard. This node is part of tranche 1 of `#flat-deps` — the leaf deep modules (`tddy-fs`, `tddy-git-exec`, `tddy-stdio`, `tddy-metrics`, `tddy-automations`), whose ports need no other module's port, plus the dead edges.

## Prerequisites

- [`2026-12-25-flat-dependencies-split-order.md`](../todo/2026-12-25-flat-dependencies-split-order.md) — **⚠ DURING**: a package this node touches is over 10,000 lines; treatment `none` (rule 10) — the node adds signature threading only, net production lines ≈ 0, and the split stays with that entry.

## Responsibility

- `packages/tddy-metrics/api` and `packages/tddy-automations/api` (`:api`) holding what dependents name: the counter/registry port and the process-stats value types for metrics; the automation types `tddy-tool-engine` uses.
- Deleting the rows `P486`, `P591`, `P454`, `P459`, `P420`, `P363` from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py` (numbers never reused), and making the guard pass without them by cutting the edges.

## Boundaries

- No behaviour change: every existing test keeps its assertions; a test only changes where it builds a filesystem/program/endpoint.
- No new allowlist row, no class change in `crates.json` except a **new** row for a new part, no edge from a deep module to another's implementation, no edge from a library for tests to anything but libraries and contracts.
- Rows that `waits_for` `#1343`/`#1345`/`#1346` are not touched (tranche 3, after the `#bazel-rust-3` stack lands).
- Does not split oversized packages (rule 10 treatment `none`).

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P486` | `tddy-metrics-store` (deep_module) | `tddy-metrics` | 1,008 / 929 |
| `P591` | `tddy-process-capture` (deep_module) | `tddy-metrics` | 301 / 297 |
| `P454` | `tddy-daemon-kernel` (deep_module) | `tddy-metrics` | 5,670 / 3,987 |
| `P459` | `tddy-daemon-livekit` (deep_module) | `tddy-metrics` | 5,517 / 4,564 |
| `P420` | `tddy-agent-launch` (deep_module) | `tddy-metrics` | 34,711 / 20,399 |
| `P363` | `tddy-tool-engine` (deep_module) | `tddy-automations` | 11,774 / 10,547 |

Edges this node **adds**: only edges to a contract part or an `:api` (rule 11) — named per crate in its BUILD diff. It **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.

## Placement

**Streak:** `#flat-deps` — n5 of 15
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust normally
**Why standalone:** depends on no node of the streak, and no node depends on it; it touches crates other nodes also touch, so it may meet a textual conflict in `allowlist.json` / `guard_test.py` / a `BUILD.bazel` at whichever merges second, resolved by rebase.

## Dependencies

None — no node of the streak delivers anything this PR consumes.

## Draft PR contract

The first push of this PR (commit 2): the rows P486, P591, P454, P459, P420, P363 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-deps-metrics-automations-contract.txt` listing the Bazel targets of the crates it touches plus `//tools/flat-dependencies:guard_test`. `guard_test` is then **red** — it names each deleted row's edge as forbidden and unlisted — and that is the acceptance test this PR turns green.

## Green wave

**Wave:** 1 of 10
**Greenable independently:** yes — depends on no node
**Concurrent with:** the other wave-1 nodes
**Blocks:** nothing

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

- [x] Contract/`:api` surface named in § Responsibility (if any), with its `crates.json` row and README first paragraph naming its class (rule 6)
- [x] Each crate of § Flat-dependency classification: BUILD `deps`/`dev_deps` and Cargo deps switched, call sites threaded, tests on `tddy-fs-testing` / contract test constructors
- [x] Rows deleted from `allowlist.json` and `MAY_STAY`; guard green
- [x] Guide § Metrics / § Allowlist numbers updated (rows before → after)

## Technical Changes

### State A (Current)

6 allowlist rows stand for edges from the crates above to `tddy-automations`, `tddy-metrics`; see the discovery companion for the items each crate uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; Cargo builds unchanged in behaviour.

### Delta

`tddy-metrics-store`, `tddy-process-capture`, `tddy-daemon-kernel`, `tddy-daemon-livekit`, `tddy-agent-launch` depend on `//packages/tddy-metrics/api`; `tddy-tool-engine` on `//packages/tddy-automations/api`; implementations passed in by the wiring nodes. `tddy-session-lifecycle` (P529, P281) and `tddy-daemon-rpc` (P124) wait for `#1343`/`#1345`.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit (the deleted rows' edges are forbidden), green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-deps-metrics-automations-contract.txt` — the touched crates' own suites, green before (baseline) and after: the refactor changes no behaviour.

## Testing Plan

Bazel only, scoped: `bzacc bazel/acceptance/flat-deps-metrics-automations-contract.txt` (the clean-env runner of the list plus the guard). CI runs cargo. Before every push: `rustfmt --check` on changed `.rs` files; `#![allow(unexpected_cfgs)]` in any crate that uses the `tddy_bazel_api` cfg.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no product behaviour changes; the guard is the acceptance test.
- **Contract part over `:api`** where a library for tests must implement the port (`tddy-fs-testing` may depend on libraries and contracts only).

Taken by `[G]` (see the PR's `## Decisions`):

- **`:api`, not a contract part**: no library for tests implements these ports. Consumers' `Cargo.toml` files are unchanged; only their Bazel `deps` name `:api`.
- **Ports**: `MetricsRecorder` (the counters and `samples()`) and `ProcessReader` (`walk`, `snapshot`), implemented by `DaemonMetrics` and `OsProcesses`. `ProcessTree::walk` became `tddy_metrics::process_tree::walk`, since `ProcessTree` is now a value of the interface.
- **`capture_process` takes a `&dyn ProcessReader`**; `OsCapturer` and `LaunchSessions` carry one; `daemon_store` takes a `SampledSources` value (a ninth positional argument would have failed clippy's `too_many_arguments`).
- **Automations**: `model`, `limits` and the summary methods moved to `tddy-automations/api`, re-exported at their old paths.
- **Tests that need the real `tddy-metrics`** moved, with their assertions, to the tests-only parts `packages/tddy-metrics-store/whole` (3 files) and `packages/tddy-process-capture/whole` (4 files). `tddy-daemon-livekit`'s open-rooms unit test uses a recording fake of the port; the registry's own encoding stays covered by `tddy-metrics`.
- **`Cargo.lock` edited by hand** for the two new members (no cargo on this host); CI's cargo run checks it.

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge
- [ ] Validate changes
- [ ] Wrap docs
