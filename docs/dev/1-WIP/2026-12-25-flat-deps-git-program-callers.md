# Changeset: refactor(git-exec): pass the git program to projects, work-queue, worktree-service, agent-launch and nine more

**Date**: 2026-12-25
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 4 — 13 crate(s), 12 allowlist row(s) cut, constructor/port threading across crate boundaries
**Snapshot mode:** full
**PR**: [#1377](https://github.com/uppin/tddy-coder/pull/1377) · **Branch**: `feature/flat-deps/git-program-callers` · **Title**: `refactor(git-exec): pass the git program to projects, work-queue, worktree-service, agent-launch and nine more (#flat-deps 7/15)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-25-flat-deps-git-program-callers-initial-discovery.md).

## Affected Packages

- `packages/tddy-agent-launch` — deep_module
- `packages/tddy-daemon-sandbox` — deep_module
- `packages/tddy-git-exec` — deep_module
- `packages/tddy-projects` — deep_module
- `packages/tddy-session-activity` — deep_module
- `packages/tddy-session-agents` — deep_module
- `packages/tddy-session-files` — deep_module
- `packages/tddy-session-split` — deep_module
- `packages/tddy-session-sync` — deep_module
- `packages/tddy-spawn` — deep_module
- `packages/tddy-tool-engine` — deep_module
- `packages/tddy-work-queue` — deep_module
- `packages/tddy-workflow-recipes` — deep_module
- `packages/tddy-worktree-service` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted
- `bazel/acceptance/flat-deps-git-program-callers.txt` — this node's acceptance list

## Summary

Cuts 12 deep → deep edge(s) (planned 13; `P541` kept, see § Decisions) of the flat-dependency allowlist ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour. Same move as n2 for the thirteen crates; the wiring nodes resolve the program once. `tddy-session-lifecycle` (P528) and `tddy-daemon-rpc` (P462) wait for `#1343`/`#1345`.

## Background

The allowlist only shrinks (§ Allowlist). Baseline 2026-12-25: 661 rows (592 `P`, 69 `T`), 546 visible to the guard. This node is part of tranche 1 of `#flat-deps` — the leaf deep modules (`tddy-fs`, `tddy-git-exec`, `tddy-stdio`, `tddy-metrics`, `tddy-automations`), whose ports need no other module's port, plus the dead edges.

## Prerequisites

- [`2026-12-25-flat-dependencies-split-order.md`](../todo/2026-12-25-flat-dependencies-split-order.md) — **⚠ DURING**: a package this node touches is over 10,000 lines; treatment `none` (rule 10) — the node adds signature threading only, net production lines ≈ 0, and the split stays with that entry.

## Responsibility

- None new — consumes n2's `GitProgram`.
- Deleting the rows `P492`, `P541`, `P574`, `P570`, `P548`, `P576`, `P560`, `P524`, `P519`, `T63`, `P517`, `P534`, `P419` from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py` (numbers never reused), and making the guard pass without them by cutting the edges.

## Boundaries

- No behaviour change: every existing test keeps its assertions; a test only changes where it builds a filesystem/program/endpoint.
- No new allowlist row, no class change in `crates.json` except a **new** row for a new part, no edge from a deep module to another's implementation, no edge from a library for tests to anything but libraries and contracts.
- Rows that `waits_for` `#1343`/`#1345`/`#1346` are not touched (tranche 3, after the `#bazel-rust-3` stack lands).
- Does not split oversized packages (rule 10 treatment `none`).

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P492` | `tddy-projects` (deep_module) | `tddy-git-exec` | 899 / 2,021 |
| `P541` | `tddy-session-sync` (deep_module) | `tddy-git-exec` | 1,534 / 1,227 |
| `P574` | `tddy-workflow-recipes` (deep_module) | `tddy-git-exec` | 8,694 / 7,548 |
| `P570` | `tddy-work-queue` (deep_module) | `tddy-git-exec` | 5,358 / 4,976 |
| `P548` | `tddy-spawn` (deep_module) | `tddy-git-exec` | 4,112 / 2,665 |
| `P576` | `tddy-worktree-service` (deep_module) | `tddy-git-exec` | 5,827 / 7,193 |
| `P560` | `tddy-tool-engine` (deep_module) | `tddy-git-exec` | 11,774 / 10,547 |
| `P524` | `tddy-session-files` (deep_module) | `tddy-git-exec` | 4,437 / 2,511 |
| `P519` | `tddy-session-agents` (deep_module) | `tddy-git-exec` | 7,184 / 3,563 |
| `T63` | `tddy-daemon-sandbox` (deep_module) | `tddy-git-exec` | 4,592 / 4,177 |
| `P517` | `tddy-session-activity` (deep_module) | `tddy-git-exec` | 11,512 / 15,448 |
| `P534` | `tddy-session-split` (deep_module) | `tddy-git-exec` | 4,078 / 2,358 |
| `P419` | `tddy-agent-launch` (deep_module) | `tddy-git-exec` | 34,711 / 20,399 |

Edges this node **adds**: only edges to a contract part or an `:api` (rule 11) — named per crate in its BUILD diff. It **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.

## Placement

**Streak:** `#flat-deps` — n7 of 15
**Unit:** stack `git-program-contract` — position 2 of 2 (n2 · **n7**)
**Base:** `feature/flat-deps/git-program-contract`
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** its crates are called by nothing below it and call crates of n2, which now take the `GitProgram` from their caller

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n2` git-program-contract (`feature/flat-deps/git-program-contract`) | the contract part and test adapters — rows P495, P551, P439, P471, P579, P545, P415, T64 cut | this PR's crates call into them and pass the port they now require | change n2's contract, re-add a row it cut, or edit its crates beyond call sites |


## Draft PR contract

The first push of this PR (commit 2): the rows P492, P541, P574, P570, P548, P576, P560, P524, P519, T63, P517, P534, P419 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-deps-git-program-callers.txt` listing the Bazel targets of the crates it touches plus `//tools/flat-dependencies:guard_test`. `guard_test` is then **red** — it names each deleted row's edge as forbidden and unlisted — and that is the acceptance test this PR turns green.

## Green wave

**Wave:** 2 of 10
**Greenable independently:** once n2 are green: its crates call theirs
**Concurrent with:** the other wave-2 nodes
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
- [x] Each crate of § Flat-dependency classification: BUILD `deps`/`dev_deps` and Cargo deps switched, call sites threaded, tests on `tddy-fs-testing` / contract test constructors (the git stub of `tddy-workspace-bins`)
- [x] Rows deleted from `allowlist.json` and `MAY_STAY`; guard green
- [x] Guide § Metrics / § Allowlist numbers updated (rows before → after)

## Technical Changes

### State A (Current)

13 allowlist rows stand for edges from the crates above to `tddy-git-exec`; see the discovery companion for the items each crate uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; Cargo builds unchanged in behaviour.

### Delta

Same move as n2 for the thirteen crates; the wiring nodes resolve the program once. `tddy-session-lifecycle` (P528) and `tddy-daemon-rpc` (P462) wait for `#1343`/`#1345`.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit (the deleted rows' edges are forbidden), green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-deps-git-program-callers.txt` — the touched crates' own suites, green before (baseline) and after: the refactor changes no behaviour.

## Testing Plan

Bazel only, scoped: `bzacc bazel/acceptance/flat-deps-git-program-callers.txt` (the clean-env runner of the list plus the guard). CI runs cargo. Before every push: `rustfmt --check` on changed `.rs` files; `#![allow(unexpected_cfgs)]` in any crate that uses the `tddy_bazel_api` cfg.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no product behaviour changes; the guard is the acceptance test.
- **Contract part over `:api`** where a library for tests must implement the port (`tddy-fs-testing` may depend on libraries and contracts only).
- **P541 kept; 12 rows cut, not 13 (orchestrator, 2026-12-25).** `tddy-session-sync` is its own program, so nothing above it can resolve git for it. A later node moves it and `tddy-index-daemon` into whole parts and cuts `P439` with `P541`. Alternative: resolve inside the crate, which keeps the edge.
- **`T63` cut through the test stub**: `tddy-daemon-sandbox`'s tests take `tddy_workspace_bins::git_stub::git_program()`.
- **The contract part gained `GitResolver` and `GIT_BIN_ENV`.** Port structs take a lazy resolver where the previous code resolved git only when it ran it; constructors and free functions take `&GitProgram`. Alternative: resolve eagerly everywhere, which would make ports fail where nothing runs git.
- **`tddy-daemon-livekit` and the workflow recipe structs take the program at construction**, so the recipes are no longer `Copy`/`Default`.
- **One change of failure timing**: an invalid `TDDY_GIT_BIN` is now refused when the daemon or desktop app starts (and where a service is wired), not at the first git call. Best-effort paths that now resolve first (tear-down, session listing, chain health, default remote) report the failure as they reported a failed git call. No fallback is added.
- **`tddy-session-lifecycle` (`P528`) and `tddy-daemon-rpc` (`P462`) keep their rows** and resolve through `tddy_git_exec`.
- **Spawn guards** of `tddy-worktree-service`, `tddy-tool-engine` and `tddy-work-queue` also match `.command()` / `.tokio_command()`, so the sites they allow stay guarded after the rename.
- **Acceptance list**: the `tddy-worktree-service:test-real_git_interop` line is removed, because `#1392` (in master) excluded that target from Bazel.
- **Rebase onto master (orchestrator, 2026-12-25)**: after `#1372` landed, the branch was restacked onto master; `origin/master..HEAD` holds this node's commits only.

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge
- [ ] Validate changes
- [ ] Wrap docs
