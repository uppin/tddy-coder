# Changeset: refactor(fs): move the Fs port into a contract part and inject it into the lowest nine crates

**Date**: 2026-12-25
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 4 — 9 crate(s), 9 allowlist row(s) cut, a new contract part + constructor/port threading across crate boundaries
**Snapshot mode:** full
**PR**: [#1371](https://github.com/uppin/tddy-coder/pull/1371) · **Branch**: `feature/flat-deps/fs-contract` · **Title**: `refactor(fs): move the Fs port into a contract part and inject it into the lowest nine crates (#flat-deps 1/15)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-25-flat-deps-fs-contract-initial-discovery.md).

## Affected Packages

- `packages/tddy-agent-skills` — deep_module
- `packages/tddy-code-analysis` — deep_module
- `packages/tddy-credentials` — deep_module
- `packages/tddy-fs` — deep_module
- `packages/tddy-graph` — deep_module
- `packages/tddy-log` — deep_module
- `packages/tddy-sandbox` — deep_module
- `packages/tddy-subagent-worktree` — deep_module
- `packages/tddy-task` — deep_module
- `packages/tddy-usage` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted
- `bazel/acceptance/flat-deps-fs-contract.txt` — this node's acceptance list

## Summary

Cuts 9 deep → deep edge(s) of the flat-dependency allowlist ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour. Each of the nine crates drops its convenience form that builds `tddy_fs::DiskFs` itself and takes `Arc<dyn Fs>` (or `&dyn Fs`) from its caller; its BUILD `deps` swap `//packages/tddy-fs` for `//packages/tddy-fs/contract`, its Cargo deps add `tddy-fs-contract` (and drop `tddy-fs` where nothing else needs it), and its tests swap `tddy_fs::{DiskFs,MemFs}` for `tddy-fs-testing`'s adapters. Callers that still hold a `tddy-fs` row pass `Arc::new(tddy_fs::DiskFs)` until their own node. `AsyncFs` stays in `tddy-fs` (it runs on a blocking pool); a crate of this batch that needs it takes an `AsyncFs` from its caller.

## Background

The allowlist only shrinks (§ Allowlist). Baseline 2026-12-25: 661 rows (592 `P`, 69 `T`), 546 visible to the guard. This node is part of tranche 1 of `#flat-deps` — the leaf deep modules (`tddy-fs`, `tddy-git-exec`, `tddy-stdio`, `tddy-metrics`, `tddy-automations`), whose ports need no other module's port, plus the dead edges.

## Responsibility

- `packages/tddy-fs/contract` (Cargo `tddy-fs-contract`, crate `tddy_fs_contract`, class `contract`, row in `crates.json`): `Fs`, `FsKind`, `FsMetadata` and the pure helpers over `&dyn Fs` (`first_existing_file`, `regular_files_in`, `write_atomic*` if they only call the trait); `tddy-fs` re-exports them unchanged so wiring nodes need no edit. `tddy-fs-testing` gains `MemFs` (moved from `tddy-fs`, which keeps a re-export only if a wiring node still names it) and a disk-backed test adapter over the contract trait.
- Deleting the rows `P425`, `P437`, `P451`, `P550`, `P554`, `P588`, `P589`, `P596`, `P494` from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py` (numbers never reused), and making the guard pass without them by cutting the edges.

## Boundaries

- No behaviour change: every existing test keeps its assertions; a test only changes where it builds a filesystem/program/endpoint.
- No new allowlist row, no class change in `crates.json` except a **new** row for a new part, no edge from a deep module to another's implementation, no edge from a library for tests to anything but libraries and contracts.
- Rows that `waits_for` `#1343`/`#1345`/`#1346` are not touched (tranche 3, after the `#bazel-rust-3` stack lands).
- Does not split oversized packages (rule 10 treatment `none`).

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P425` | `tddy-agent-skills` (deep_module) | `tddy-fs` | 481 / 103 |
| `P437` | `tddy-code-analysis` (deep_module) | `tddy-fs` | 1,635 / 813 |
| `P451` | `tddy-credentials` (deep_module) | `tddy-fs` | 1,731 / 1,700 |
| `P550` | `tddy-subagent-worktree` (deep_module) | `tddy-fs` | 1,379 / 2,404 |
| `P554` | `tddy-task` (deep_module) | `tddy-fs` | 3,004 / 3,174 |
| `P588` | `tddy-graph` (deep_module) | `tddy-fs` | 627 / 281 |
| `P589` | `tddy-log` (deep_module) | `tddy-fs` | 797 / 365 |
| `P596` | `tddy-usage` (deep_module) | `tddy-fs` | 1,596 / 1,287 |
| `P494` | `tddy-sandbox` (deep_module) | `tddy-fs` | 2,421 / 1,914 |

Edges this node **adds**: only edges to a contract part or an `:api` (rule 11) — named per crate in its BUILD diff. It **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.

## Placement

**Streak:** `#flat-deps` — n1 of 15
**Unit:** stack `fs-contract` — position 1 of 10 (**n1** · n6 · n8 · n9 · n10 · n11 · n12 · n13 · n14 · n15)
**Base:** `master`
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** root of the stack: every later batch consumes the contract this node adds

## Dependencies

None — no node of the streak delivers anything this PR consumes.

## Draft PR contract

The first push of this PR (commit 2): the rows P425, P437, P451, P550, P554, P588, P589, P596, P494 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-deps-fs-contract.txt` listing the Bazel targets of the crates it touches plus `//tools/flat-dependencies:guard_test`. `guard_test` is then **red** — it names each deleted row's edge as forbidden and unlisted — and that is the acceptance test this PR turns green.

## Green wave

**Wave:** 1 of 10
**Greenable independently:** yes — depends on no node
**Concurrent with:** the other wave-1 nodes
**Blocks:** n6, n8, n9, n10, n11, n12, n13, n14, n15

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

9 allowlist rows stand for edges from the crates above to `tddy-fs`; see the discovery companion for the items each crate uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; Cargo builds unchanged in behaviour.

### Delta

Each of the nine crates drops its convenience form that builds `tddy_fs::DiskFs` itself and takes `Arc<dyn Fs>` (or `&dyn Fs`) from its caller; its BUILD `deps` swap `//packages/tddy-fs` for `//packages/tddy-fs/contract`, its Cargo deps add `tddy-fs-contract` (and drop `tddy-fs` where nothing else needs it), and its tests swap `tddy_fs::{DiskFs,MemFs}` for `tddy-fs-testing`'s adapters. Callers that still hold a `tddy-fs` row pass `Arc::new(tddy_fs::DiskFs)` until their own node. `AsyncFs` stays in `tddy-fs` (it runs on a blocking pool); a crate of this batch that needs it takes an `AsyncFs` from its caller.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit (the deleted rows' edges are forbidden), green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-deps-fs-contract.txt` — the touched crates' own suites, green before (baseline) and after: the refactor changes no behaviour.

## Testing Plan

Bazel only, scoped: `bzacc bazel/acceptance/flat-deps-fs-contract.txt` (the clean-env runner of the list plus the guard). CI runs cargo. Before every push: `rustfmt --check` on changed `.rs` files; `#![allow(unexpected_cfgs)]` in any crate that uses the `tddy_bazel_api` cfg.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no product behaviour changes; the guard is the acceptance test.
- **Contract part over `:api`** where a library for tests must implement the port (`tddy-fs-testing` may depend on libraries and contracts only).

## Decisions taken in [G] (supersede the lines above where they differ)

- `AsyncFs` moves into the contract part (feature `tokio`), not left in `tddy-fs`: a signature naming `tddy_fs::AsyncFs` would keep the edge. `tddy-fs` re-exports it.
- `MemFs` moves to a new `library` part `tddy-fs/mem` (in-memory data structure, no I/O); `tddy-fs` re-exports it, so no other crate changes. `tddy-fs` cannot re-export from a library for tests.
- `tddy-fs-testing` gets its own disk adapter (`src/disk.rs`, a copy of the production part of `tddy-fs`'s): a library for tests may not depend on, or borrow files from, a deep module (the guard rejects a `#[path]` include). `tddy-fs`'s conformance suite runs both.
- The read helpers move to the contract as planned; their tests stay in `tddy-fs/tests/helpers.rs`.
- `tddy-log` has no default filesystem: `init_tddy_logger`, `init_tddy_logger_legacy`, `redirect_debug_output` and `resolve_log_defaults` take the port; `set_log_fs` is gone.
- `tddy-tui` (deep, no `tddy-fs` edge) takes `Arc<dyn Fs>` in `ViewState`, `TuiView`, `run_event_loop`, `run_virtual_tui`.
- Rebased onto master `c66c4e2c5` (`#1372`): where `#1372` added a `&GitProgram` parameter and this PR an `Fs` one, both stay, git first (`create_on(git, fs, ..)`, `of_worktree_on(git, fs, ..)`, `context_reach_on(git, fs, ..)`, `ConversationWorktrees::new(git, fs, ..)`).
- `tddy-daemon`, `tddy-daemon-rpc`, `tddy-desktop`, `tddy-e2e` and `tddy-session-lifecycle` are not on Bazel, and this host builds with Bazel only (operator rule): CI gives their edits their first compile. One scoped `cargo check` was started before that rule was restated; it stopped at `tddy-rpc`'s build script (no `protoc` on the host), so it checked none of them, and its `target/` was removed.
- Consumer verification: every Bazel target of the other packages this PR touches builds, and their tests pass except `//packages/tddy-agent-launch:test-target_back_channel_shell_acceptance`, which needs `zsh` (absent on this host; fails on the baseline too).

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge
- [ ] Validate changes
- [ ] Wrap docs
