# Changeset: refactor(deps): delete 25 dependencies no source file uses

**Date**: 2026-12-25
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 2 — 14 crate(s), 25 allowlist row(s) cut, dependency deletions only
**Snapshot mode:** full
**PR**: [#1373](https://github.com/uppin/tddy-coder/pull/1373) · **Branch**: `feature/flat-deps/dead-edges` · **Title**: `refactor(deps): delete 25 dependencies no source file uses (#flat-deps 3/15)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-25-flat-deps-dead-edges-initial-discovery.md).

## Affected Packages

- `packages/tddy-actions` — deep_module
- `packages/tddy-agent-backend` — deep_module
- `packages/tddy-build-buildroot` — deep_module
- `packages/tddy-build-docker` — deep_module
- `packages/tddy-build-qemu` — deep_module
- `packages/tddy-build-rust` — deep_module
- `packages/tddy-build-typescript` — deep_module
- `packages/tddy-changeset` — deep_module
- `packages/tddy-coder` — deep_module
- `packages/tddy-coding-agent-specs` — deep_module
- `packages/tddy-core` — deep_module
- `packages/tddy-daemon-auth` — deep_module
- `packages/tddy-fs` — deep_module
- `packages/tddy-git` — deep_module
- `packages/tddy-github` — deep_module
- `packages/tddy-index-daemon` — deep_module
- `packages/tddy-livekit` — deep_module
- `packages/tddy-remote-shell` — deep_module
- `packages/tddy-sandbox` — deep_module
- `packages/tddy-sandbox-runner` — deep_module
- `packages/tddy-service` — deep_module
- `packages/tddy-session-catalog` — deep_module
- `packages/tddy-session-worktree` — deep_module
- `packages/tddy-supervisor` — deep_module
- `packages/tddy-task` — deep_module
- `packages/tddy-telegram` — deep_module
- `packages/tddy-tools` — deep_module
- `packages/tddy-usage` — deep_module
- `packages/tddy-work-queue` — deep_module
- `packages/tddy-workflow-recipes` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted
- `bazel/acceptance/flat-deps-dead-edges.txt` — this node's acceptance list

## Summary

Cuts 25 deep → deep edge(s) of the flat-dependency allowlist ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour. Per row: delete the BUILD entry, the Cargo entry if present, and let `cargo` rewrite `Cargo.lock`. Before deleting P71–P75 (`tddy-coder` → `tddy-build-{buildroot,docker,qemu,rust,typescript}`) prove no plugin registry depends on linking them (grep `inventory`, `linkme`, `#[used]`, `ctor`); if one does, that row leaves this node and the decision is recorded.

## Background

The allowlist only shrinks (§ Allowlist). Baseline 2026-12-25: 661 rows (592 `P`, 69 `T`), 546 visible to the guard. This node is part of tranche 1 of `#flat-deps` — the leaf deep modules (`tddy-fs`, `tddy-git-exec`, `tddy-stdio`, `tddy-metrics`, `tddy-automations`), whose ports need no other module's port, plus the dead edges.

## Responsibility

- None new. Deletes the Bazel `deps`/`dev_deps` entries and the Cargo `[dependencies]`/`[dev-dependencies]` entries (and their `Cargo.lock` lines) of 25 edges that no `.rs` file of the dependent names.
- Deleting the rows `P569`, `T60`, `P200`, `P100`, `P348`, `T19`, `T61`, `T2`, `T46`, `P565`, `T56`, `T39`, `T74`, `T36`, `T59`, `T20`, `P229`, `T16`, `T17`, `P73`, `T3`, `P71`, `P72`, `P74`, `P75` from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py` (numbers never reused), and making the guard pass without them by cutting the edges.

## Boundaries

- No behaviour change: every existing test keeps its assertions; a test only changes where it builds a filesystem/program/endpoint.
- No new allowlist row, no class change in `crates.json` except a **new** row for a new part, no edge from a deep module to another's implementation, no edge from a library for tests to anything but libraries and contracts.
- Rows that `waits_for` `#1343`/`#1345`/`#1346` are not touched (tranche 3, after the `#bazel-rust-3` stack lands).
- Does not split oversized packages (rule 10 treatment `none`).

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P569` | `tddy-work-queue` (deep_module) | `tddy-fs` | 5,358 / 4,976 |
| `T60` | `tddy-core` (deep_module) | `tddy-fs` | 31 / 720 |
| `P200` | `tddy-index-daemon` (deep_module) | `tddy-service` | 4,743 / 6,748 |
| `P100` | `tddy-daemon-auth` (deep_module) | `tddy-core` | 1,500 / 4,914 |
| `P348` | `tddy-telegram` (deep_module) | `tddy-core` | 1,005 / 570 |
| `T19` | `tddy-livekit` (deep_module) | `tddy-core` | 2,221 / 958 |
| `T61` | `tddy-core` (deep_module) | `tddy-task` | 31 / 720 |
| `T2` | `tddy-coder` (deep_module) | `tddy-changeset` | 6,285 / 8,946 |
| `T46` | `tddy-tools` (deep_module) | `tddy-changeset` | 6,351 / 7,700 |
| `P565` | `tddy-tools` (deep_module) | `tddy-sandbox` | 6,351 / 7,700 |
| `T56` | `tddy-agent-backend` (deep_module) | `tddy-sandbox` | 8,692 / 6,071 |
| `T39` | `tddy-supervisor` (deep_module) | `tddy-coding-agent-specs` | 6,276 / 6,637 |
| `T74` | `tddy-usage` (deep_module) | `tddy-coding-agent-specs` | 1,596 / 1,287 |
| `T36` | `tddy-session-worktree` (deep_module) | `tddy-remote-shell` | 1,054 / 2,578 |
| `T59` | `tddy-core` (deep_module) | `tddy-actions` | 31 / 720 |
| `T20` | `tddy-livekit` (deep_module) | `tddy-workflow-recipes` | 2,221 / 958 |
| `P229` | `tddy-sandbox-runner` (deep_module) | `tddy-agent-backend` | 2,807 / 1,953 |
| `T16` | `tddy-github` (deep_module) | `tddy-git` | 3,537 / 3,266 |
| `T17` | `tddy-github` (deep_module) | `tddy-session-worktree` | 3,537 / 3,266 |
| `P73` | `tddy-coder` (deep_module) | `tddy-build-qemu` | 6,285 / 8,946 |
| `T3` | `tddy-core` (deep_module) | `tddy-session-catalog` | 31 / 720 |
| `P71` | `tddy-coder` (deep_module) | `tddy-build-buildroot` | 6,285 / 8,946 |
| `P72` | `tddy-coder` (deep_module) | `tddy-build-docker` | 6,285 / 8,946 |
| `P74` | `tddy-coder` (deep_module) | `tddy-build-rust` | 6,285 / 8,946 |
| `P75` | `tddy-coder` (deep_module) | `tddy-build-typescript` | 6,285 / 8,946 |

Edges this node **adds**: only edges to a contract part or an `:api` (rule 11) — named per crate in its BUILD diff. It **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.

## Placement

**Streak:** `#flat-deps` — n3 of 15
**Unit:** standalone
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust normally
**Why standalone:** depends on no node of the streak, and no node depends on it; it touches crates other nodes also touch, so it may meet a textual conflict in `allowlist.json` / `guard_test.py` / a `BUILD.bazel` at whichever merges second, resolved by rebase.

## Dependencies

None — no node of the streak delivers anything this PR consumes.

## Draft PR contract

The first push of this PR (commit 2): the rows P569, T60, P200, P100, P348, T19, T61, T2, T46, P565, T56, T39, T74, T36, T59, T20, P229, T16, T17, P73, T3, P71, P72, P74, P75 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-deps-dead-edges.txt` listing the Bazel targets of the crates it touches plus `//tools/flat-dependencies:guard_test`. `guard_test` is then **red** — it names each deleted row's edge as forbidden and unlisted — and that is the acceptance test this PR turns green.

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

- [ ] Contract/`:api` surface named in § Responsibility (if any), with its `crates.json` row and README first paragraph naming its class (rule 6)
- [ ] Each crate of § Flat-dependency classification: BUILD `deps`/`dev_deps` and Cargo deps switched, call sites threaded, tests on `tddy-fs-testing` / contract test constructors
- [ ] Rows deleted from `allowlist.json` and `MAY_STAY`; guard green
- [ ] Guide § Metrics / § Allowlist numbers updated (rows before → after)

## Technical Changes

### State A (Current)

25 allowlist rows stand for edges from the crates above to crates they never name; see the discovery companion for the items each crate uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; Cargo builds unchanged in behaviour.

### Delta

Per row: delete the BUILD entry, the Cargo entry if present, and let `cargo` rewrite `Cargo.lock`. Before deleting P71–P75 (`tddy-coder` → `tddy-build-{buildroot,docker,qemu,rust,typescript}`) prove no plugin registry depends on linking them (grep `inventory`, `linkme`, `#[used]`, `ctor`); if one does, that row leaves this node and the decision is recorded.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit (the deleted rows' edges are forbidden), green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-deps-dead-edges.txt` — the touched crates' own suites, green before (baseline) and after: the refactor changes no behaviour.

## Testing Plan

Bazel only, scoped: `bzacc bazel/acceptance/flat-deps-dead-edges.txt` (the clean-env runner of the list plus the guard). CI runs cargo. Before every push: `rustfmt --check` on changed `.rs` files; `#![allow(unexpected_cfgs)]` in any crate that uses the `tddy_bazel_api` cfg.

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
