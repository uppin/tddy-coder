# Changeset: refactor(fs): inject the Fs port into actions, build, git, lsp, session-store, supervisor and four more

**Date**: 2026-12-25
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 4 — 10 crate(s), 10 allowlist row(s) cut, constructor/port threading across crate boundaries
**Snapshot mode:** full
**PR**: [#1376](https://github.com/uppin/tddy-coder/pull/1376) · **Branch**: `feature/flat-deps/fs-lower-crates` · **Title**: `refactor(fs): inject the Fs port into actions, build, git, lsp, session-store, supervisor and four more (#flat-deps 6/15)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-25-flat-deps-fs-lower-crates-initial-discovery.md).

## Affected Packages

- `packages/tddy-actions` — deep_module
- `packages/tddy-build` — deep_module
- `packages/tddy-credential-sync` — deep_module
- `packages/tddy-fs` — deep_module
- `packages/tddy-git` — deep_module
- `packages/tddy-lsp` — deep_module
- `packages/tddy-metrics-store` — deep_module
- `packages/tddy-sandbox-cgroups` — deep_module
- `packages/tddy-semantic-index` — deep_module
- `packages/tddy-session-store` — deep_module
- `packages/tddy-supervisor` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted
- `bazel/acceptance/flat-deps-fs-lower-crates.txt` — this node's acceptance list

## Summary

Cuts 10 deep → deep edge(s) of the flat-dependency allowlist ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour. Same move as n1 for `tddy-actions`, `tddy-credential-sync`, `tddy-lsp`, `tddy-sandbox-cgroups`, `tddy-semantic-index`, `tddy-build`, `tddy-git`, `tddy-metrics-store`, `tddy-session-store`, `tddy-supervisor`.

## Background

The allowlist only shrinks (§ Allowlist). Baseline 2026-12-25: 661 rows (592 `P`, 69 `T`), 546 visible to the guard. This node is part of tranche 1 of `#flat-deps` — the leaf deep modules (`tddy-fs`, `tddy-git-exec`, `tddy-stdio`, `tddy-metrics`, `tddy-automations`), whose ports need no other module's port, plus the dead edges.

## Responsibility

- None new — consumes n1's `tddy-fs-contract` and `tddy-fs-testing` adapters.
- Deleting the rows `P412`, `P450`, `P481`, `P496`, `P510`, `P429`, `P470`, `P485`, `P538`, `P552` from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py` (numbers never reused), and making the guard pass without them by cutting the edges.

## Boundaries

- No behaviour change: every existing test keeps its assertions; a test only changes where it builds a filesystem/program/endpoint.
- No new allowlist row, no class change in `crates.json` except a **new** row for a new part, no edge from a deep module to another's implementation, no edge from a library for tests to anything but libraries and contracts.
- Rows that `waits_for` `#1343`/`#1345`/`#1346` are not touched (tranche 3, after the `#bazel-rust-3` stack lands).
- Does not split oversized packages (rule 10 treatment `none`).

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P412` | `tddy-actions` (deep_module) | `tddy-fs` | 1,702 / 1,054 |
| `P450` | `tddy-credential-sync` (deep_module) | `tddy-fs` | 652 / 907 |
| `P481` | `tddy-lsp` (deep_module) | `tddy-fs` | 1,564 / 2,864 |
| `P496` | `tddy-sandbox-cgroups` (deep_module) | `tddy-fs` | 570 / 399 |
| `P510` | `tddy-semantic-index` (deep_module) | `tddy-fs` | 488 / 480 |
| `P429` | `tddy-build` (deep_module) | `tddy-fs` | 1,689 / 2,038 |
| `P470` | `tddy-git` (deep_module) | `tddy-fs` | 2,018 / 1,557 |
| `P485` | `tddy-metrics-store` (deep_module) | `tddy-fs` | 1,008 / 929 |
| `P538` | `tddy-session-store` (deep_module) | `tddy-fs` | 1,186 / 215 |
| `P552` | `tddy-supervisor` (deep_module) | `tddy-fs` | 6,276 / 6,637 |

Edges this node **adds**: only edges to a contract part or an `:api` (rule 11) — named per crate in its BUILD diff. It **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.

## Placement

**Streak:** `#flat-deps` — n6 of 15
**Unit:** stack `fs-contract` — position 2 of 10 (n1 · **n6** · n8 · n9 · n10 · n11 · n12 · n13 · n14 · n15)
**Base:** `feature/flat-deps/fs-contract`
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** its crates are called by nothing below it and call crates of n1, which now take the `Fs` from their caller

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` fs-contract (`feature/flat-deps/fs-contract`) | the contract part and test adapters — rows P425, P437, P451, P550, P554, P588, P589, P596, P494 cut | this PR's crates call into them and pass the port they now require | change n1's contract, re-add a row it cut, or edit its crates beyond call sites |


## Draft PR contract

The first push of this PR (commit 2): the rows P412, P450, P481, P496, P510, P429, P470, P485, P538, P552 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-deps-fs-lower-crates.txt` listing the Bazel targets of the crates it touches plus `//tools/flat-dependencies:guard_test`. `guard_test` is then **red** — it names each deleted row's edge as forbidden and unlisted — and that is the acceptance test this PR turns green.

## Green wave

**Wave:** 2 of 10
**Greenable independently:** once n1 are green: its crates call theirs
**Concurrent with:** the other wave-2 nodes
**Blocks:** n8, n9, n10, n11, n12, n13, n14, n15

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
- [x] Each crate of § Flat-dependency classification (all but `tddy-supervisor`, § Decisions): BUILD `deps`/`dev_deps` and Cargo deps switched, call sites threaded, tests on `tddy-fs-testing`
- [x] Rows deleted from `allowlist.json` and `MAY_STAY` (9 of 10; `P552` kept); guard green
- [x] Guide § Metrics / § Allowlist numbers updated (577 → 568 `P` rows)

## Technical Changes

### State A (Current)

10 allowlist rows stand for edges from the crates above to `tddy-fs`; see the discovery companion for the items each crate uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; Cargo builds unchanged in behaviour.

### Delta

Same move as n1 for `tddy-actions`, `tddy-credential-sync`, `tddy-lsp`, `tddy-sandbox-cgroups`, `tddy-semantic-index`, `tddy-build`, `tddy-git`, `tddy-metrics-store`, `tddy-session-store`, `tddy-supervisor`.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit (the deleted rows' edges are forbidden), green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-deps-fs-lower-crates.txt` — the touched crates' own suites, green before (baseline) and after: the refactor changes no behaviour.

## Testing Plan

Bazel only, scoped: `bzacc bazel/acceptance/flat-deps-fs-lower-crates.txt` (the clean-env runner of the list plus the guard). CI runs cargo. Before every push: `rustfmt --check` on changed `.rs` files; `#![allow(unexpected_cfgs)]` in any crate that uses the `tddy_bazel_api` cfg.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no product behaviour changes; the guard is the acceptance test.
- **Contract part over `:api`** where a library for tests must implement the port (`tddy-fs-testing` may depend on libraries and contracts only).

- **`tddy-supervisor` keeps `P552`** (orchestrator rule): it is its own program (`src/main.rs`), and cutting the row would
  move its binary into a `whole/` wiring part. The row and its `MAY_STAY` line are restored exactly; the
  program-whole-parts node cuts it. Nine rows are cut, not ten.
- **The convenience forms are deleted, the `_on` names stay** (n1's move). Functions with no `_on` form gained a port
  parameter instead: `build_list_json`, `build_json`, `BuildTools::load`, `production_embedder`,
  `run_semantic_index_blocking`, `invoke_action_core`, `write_channel_logs`, `schedule_async_log_mirror`,
  `create_worktree_with_retry`, `BspServiceImpl::new`, `build_bsp_service_entry`, `register_catalog_provider`,
  `run_build`, `run_build_list`. `create_session_dir_in` / `_under` are renamed `..._on`.
- **`ProcessToolHost::new(fs)`** replaces the unit struct; `a_tool_host(fs)` takes the port, and the factory
  `test_util` is handed is `a_tool_host_with_envs_on(fs)`, which keeps the factory's shape.
- **`ExecuteOptions::on(fs)`** replaces `Default`, which had to build a `DiskFs`.
- **`spawn_on` / `spawn_plan_on` (cgroups) take `Arc<dyn Fs>`**: the pre-exec hook writes the uid/gid maps through the
  port and needs an owned handle. The plan's copies, symlinks and secrets now go through the port handed in too.
- **`tddy_session_store::atomic_file` and `tddy_core::atomic_file` are removed**: they only re-exported `tddy-fs`, which
  neither crate may name. Their callers call `tddy_fs::write_atomic*`, the same function.
- **`tddy-bsp` takes the port from its caller** and depends on `tddy-fs-contract`: it has no `tddy-fs` edge and may not
  gain one.
- **Callers still holding a `tddy-fs` row pass `tddy_fs::DiskFs`** until their own node.
- **Baseline on the contract commit** (Bazel, acceptance list): only `guard_test` red. Across the wider set of touched
  packages, `tddy-agent-launch:test-target_back_channel_shell_acceptance` (no zsh) and the `tddy-vm` /
  `tddy-build-qemu` nonhermetic suites (no `qemu-img`) fail on this host; `tddy-room-testkit`'s test does not build on
  Bazel (no `dev_deps` declared).
- **First compile on CI**: `tddy-daemon`, `tddy-daemon-rpc`, `tddy-session-lifecycle` (off Bazel) and the tests Bazel
  excludes (`tddy-agent-launch/tests/target_agent_tab_acceptance.rs`, `tddy-integration-tests/tests/worktree_acceptance.rs`,
  `tddy-session-worktree/tests/branch_worktree_intent_acceptance.rs`, `tddy-room-testkit`'s test). Their call sites
  were updated by grep; no cargo runs on this host.

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge (`P552` kept, § Decisions)
- [ ] Validate changes
- [ ] Wrap docs
