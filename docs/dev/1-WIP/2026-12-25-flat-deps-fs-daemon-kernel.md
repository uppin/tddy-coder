# Changeset: refactor(fs): inject the Fs port into daemon-kernel, daemon-auth, spawn, vm and three more

**Date**: 2026-12-25
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 4 — 7 crate(s), 7 allowlist row(s) cut, constructor/port threading across crate boundaries
**Snapshot mode:** full
**PR**: [#1382](https://github.com/uppin/tddy-coder/pull/1382) · **Branch**: `feature/flat-deps/fs-daemon-kernel` · **Title**: `refactor(fs): inject the Fs port into daemon-kernel, daemon-auth, spawn, vm and three more (#flat-deps 12/15)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-25-flat-deps-fs-daemon-kernel-initial-discovery.md).

## Affected Packages

- `packages/tddy-daemon-auth` — deep_module
- `packages/tddy-daemon-kernel` — deep_module
- `packages/tddy-fs` — deep_module
- `packages/tddy-model-registry` — deep_module
- `packages/tddy-sandbox-runner` — deep_module
- `packages/tddy-spawn` — deep_module
- `packages/tddy-telegram` — deep_module
- `packages/tddy-vm` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted
- `bazel/acceptance/flat-deps-fs-daemon-kernel.txt` — this node's acceptance list

## Summary

Cuts 7 deep → deep edge(s) of the flat-dependency allowlist ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour. Same move for `tddy-daemon-kernel` (58 sites), `tddy-daemon-auth`, `tddy-spawn`, `tddy-telegram`, `tddy-model-registry`, `tddy-sandbox-runner`, `tddy-vm`.

## Background

The allowlist only shrinks (§ Allowlist). Baseline 2026-12-25: 661 rows (592 `P`, 69 `T`), 546 visible to the guard. This node is part of tranche 1 of `#flat-deps` — the leaf deep modules (`tddy-fs`, `tddy-git-exec`, `tddy-stdio`, `tddy-metrics`, `tddy-automations`), whose ports need no other module's port, plus the dead edges.

## Responsibility

- None new.
- Deleting the rows `P453`, `P452`, `P547`, `P555`, `P487`, `P505`, `P567` from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py` (numbers never reused), and making the guard pass without them by cutting the edges.

## Boundaries

- No behaviour change: every existing test keeps its assertions; a test only changes where it builds a filesystem/program/endpoint.
- No new allowlist row, no class change in `crates.json` except a **new** row for a new part, no edge from a deep module to another's implementation, no edge from a library for tests to anything but libraries and contracts.
- Rows that `waits_for` `#1343`/`#1345`/`#1346` are not touched (tranche 3, after the `#bazel-rust-3` stack lands).
- Does not split oversized packages (rule 10 treatment `none`).

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P453` | `tddy-daemon-kernel` (deep_module) | `tddy-fs` | 5,670 / 3,987 |
| `P452` | `tddy-daemon-auth` (deep_module) | `tddy-fs` | 1,500 / 4,914 |
| `P547` | `tddy-spawn` (deep_module) | `tddy-fs` | 4,112 / 2,665 |
| `P555` | `tddy-telegram` (deep_module) | `tddy-fs` | 1,005 / 570 |
| `P487` | `tddy-model-registry` (deep_module) | `tddy-fs` | 2,464 / 3,402 |
| `P505` | `tddy-sandbox-runner` (deep_module) | `tddy-fs` | 2,807 / 1,953 |
| `P567` | `tddy-vm` (deep_module) | `tddy-fs` | 5,591 / 4,828 |

Edges this node **adds**: only edges to a contract part or an `:api` (rule 11) — named per crate in its BUILD diff. It **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.

## Placement

**Streak:** `#flat-deps` — n12 of 15
**Unit:** stack `fs-contract` — position 7 of 10 (n1 · n6 · n8 · n9 · n10 · n11 · **n12** · n13 · n14 · n15)
**Base:** `feature/flat-deps/fs-workflow-recipes`
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** its crates are called by nothing below it and call crates of n11, which now take the `Fs` from their caller

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` fs-contract (`feature/flat-deps/fs-contract`) | the contract part and test adapters — rows P425, P437, P451, P550, P554, P588, P589, P596, P494 cut | this PR's crates call into them and pass the port they now require | change n1's contract, re-add a row it cut, or edit its crates beyond call sites |
| `n6` fs-lower-crates (`feature/flat-deps/fs-lower-crates`) | its crates take the port from their caller — rows P412, P450, P481, P496, P510, P429, P470, P485, P538, P552 cut | this PR's crates call into them and pass the port they now require | change n6's contract, re-add a row it cut, or edit its crates beyond call sites |
| `n8` fs-code-restructuring (`feature/flat-deps/fs-code-restructuring`) | its crates take the port from their caller — rows P438 cut | this PR's crates call into them and pass the port they now require | change n8's contract, re-add a row it cut, or edit its crates beyond call sites |
| `n9` fs-changeset-crates (`feature/flat-deps/fs-changeset-crates`) | its crates take the port from their caller — rows P431, P520, P578, P513, P544, P562 cut | this PR's crates call into them and pass the port they now require | change n9's contract, re-add a row it cut, or edit its crates beyond call sites |
| `n10` fs-agent-backend-crates (`feature/flat-deps/fs-agent-backend-crates`) | its crates take the port from their caller — rows P414, P447, P571, P489, P503, P512, P472, P477, P480, P491, P540, P483 cut | this PR's crates call into them and pass the port they now require | change n10's contract, re-add a row it cut, or edit its crates beyond call sites |
| `n11` fs-workflow-recipes (`feature/flat-deps/fs-workflow-recipes`) | its crates take the port from their caller — rows P573, P469, P448 cut | this PR's crates call into them and pass the port they now require | change n11's contract, re-add a row it cut, or edit its crates beyond call sites |


## Draft PR contract

The first push of this PR (commit 2): the rows P453, P452, P547, P555, P487, P505, P567 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-deps-fs-daemon-kernel.txt` listing the Bazel targets of the crates it touches plus `//tools/flat-dependencies:guard_test`. `guard_test` is then **red** — it names each deleted row's edge as forbidden and unlisted — and that is the acceptance test this PR turns green.

## Green wave

**Wave:** 7 of 10
**Greenable independently:** once n1, n6, n8, n9, n10, n11 are green: its crates call theirs
**Concurrent with:** the other wave-7 nodes
**Blocks:** n13, n14, n15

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

7 allowlist rows stand for edges from the crates above to `tddy-fs`; see the discovery companion for the items each crate uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; Cargo builds unchanged in behaviour.

### Delta

Same move for `tddy-daemon-kernel` (58 sites), `tddy-daemon-auth`, `tddy-spawn`, `tddy-telegram`, `tddy-model-registry`, `tddy-sandbox-runner`, `tddy-vm`.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit (the deleted rows' edges are forbidden), green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-deps-fs-daemon-kernel.txt` — the touched crates' own suites, green before (baseline) and after: the refactor changes no behaviour.

## Testing Plan

Bazel only, scoped: `bzacc bazel/acceptance/flat-deps-fs-daemon-kernel.txt` (the clean-env runner of the list plus the guard). CI runs cargo. Before every push: `rustfmt --check` on changed `.rs` files; `#![allow(unexpected_cfgs)]` in any crate that uses the `tddy_bazel_api` cfg.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no product behaviour changes; the guard is the acceptance test.
- **Contract part over `:api`** where a library for tests must implement the port (`tddy-fs-testing` may depend on libraries and contracts only).
- **[G] P505 kept, own program** (orchestrator rule): `tddy-sandbox-runner`'s binary builds the filesystem in its own `main.rs`, so its row is restored unchanged in `allowlist.json` and `MAY_STAY`: kept: P505, own program, cut by the program-whole-parts node. Its library takes the `Fs` anyway (`run_sandbox_runner`, `run_exec_plan`, `run_workspace_tool_runner`, `connect_sandbox_client`, `resolve_secret_envs`, `ExecPlan::child_env`), and `set_runner_fs` is crate-private with no `DiskFs` fallback.
- **[G] Seam**: the `DiskFs` wrappers are deleted and their `_on` forms remain; functions with no `_on` form gained an `fs` parameter; long-lived values hold `Arc<dyn Fs>` (`AgentToolSockets`, `OsUserShell`, `BackendUserRunner` (loses `PartialEq`/`Eq`), `FirstLoginEnrolment`). Callers that still have a `tddy-fs` row pass `tddy_fs::DiskFs`; tests of cut crates use `tddy_fs_testing`.
- **[G] Outside the row list**: `tddy-terminal-rpc` gains a `tddy-fs-contract` dependency and takes the `Fs` for `PtyRuntime::spawn`; `tddy-vm-testkit` and `tddy-sandbox-testkit` (wiring, tests only) take `tddy-fs-testing` as a normal dependency.
- **[G] Not compiled locally**: `tddy-daemon`, `tddy-daemon-rpc`, `tddy-session-lifecycle`, `tddy-desktop`, `tddy-livekit-compat-tests` and `tddy-telegram-control` have no Bazel target and no cargo runs on this host; their call sites were updated by search and CI compiles them first. `Cargo.lock` was edited by hand. macOS-only `tddy-sandbox-darwin` tests were updated by search too.
- **[G] Line budget**: files already over 500 production lines grew by 1 to 9 lines from the added argument; no file newly crosses 500.

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge
- [ ] Validate changes
- [ ] Wrap docs
