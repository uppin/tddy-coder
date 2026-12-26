# Changeset: refactor(fs): inject the Fs port into workflow-recipes, discovery and coding-subagent

**Date**: 2026-12-25
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 4 — 3 crate(s), 3 allowlist row(s) cut, constructor/port threading across crate boundaries
**Snapshot mode:** full
**PR**: [#1381](https://github.com/uppin/tddy-coder/pull/1381) · **Branch**: `feature/flat-deps/fs-workflow-recipes` · **Title**: `refactor(fs): inject the Fs port into workflow-recipes, discovery and coding-subagent (#flat-deps 11/15)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-25-flat-deps-fs-workflow-recipes-initial-discovery.md).

## Affected Packages

- `packages/tddy-coding-subagent` — deep_module
- `packages/tddy-discovery` — deep_module
- `packages/tddy-fs` — deep_module
- `packages/tddy-workflow-recipes` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted
- `bazel/acceptance/flat-deps-fs-workflow-recipes.txt` — this node's acceptance list

## Summary

Cuts 3 deep → deep edge(s) of the flat-dependency allowlist ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour. Same move for `tddy-workflow-recipes` (45 + 13 sites), `tddy-discovery`, `tddy-coding-subagent`.

## Background

The allowlist only shrinks (§ Allowlist). Baseline 2026-12-25: 661 rows (592 `P`, 69 `T`), 546 visible to the guard. This node is part of tranche 1 of `#flat-deps` — the leaf deep modules (`tddy-fs`, `tddy-git-exec`, `tddy-stdio`, `tddy-metrics`, `tddy-automations`), whose ports need no other module's port, plus the dead edges.

## Responsibility

- None new.
- Deleting the rows `P573`, `P469`, `P448` from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py` (numbers never reused), and making the guard pass without them by cutting the edges.

## Boundaries

- No behaviour change: every existing test keeps its assertions; a test only changes where it builds a filesystem/program/endpoint.
- No new allowlist row, no class change in `crates.json` except a **new** row for a new part, no edge from a deep module to another's implementation, no edge from a library for tests to anything but libraries and contracts.
- Rows that `waits_for` `#1343`/`#1345`/`#1346` are not touched (tranche 3, after the `#bazel-rust-3` stack lands).
- Does not split oversized packages (rule 10 treatment `none`).

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P573` | `tddy-workflow-recipes` (deep_module) | `tddy-fs` | 8,694 / 7,548 |
| `P469` | `tddy-discovery` (deep_module) | `tddy-fs` | 6,214 / 9,037 |
| `P448` | `tddy-coding-subagent` (deep_module) | `tddy-fs` | 1,607 / 2,635 |

Edges this node **adds**: only edges to a contract part or an `:api` (rule 11) — named per crate in its BUILD diff. It **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.

## Placement

**Streak:** `#flat-deps` — n11 of 15
**Unit:** stack `fs-contract` — position 6 of 10 (n1 · n6 · n8 · n9 · n10 · **n11** · n12 · n13 · n14 · n15)
**Base:** `feature/flat-deps/fs-agent-backend-crates`
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** its crates are called by nothing below it and call crates of n10, which now take the `Fs` from their caller

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` fs-contract (`feature/flat-deps/fs-contract`) | the contract part and test adapters — rows P425, P437, P451, P550, P554, P588, P589, P596, P494 cut | this PR's crates call into them and pass the port they now require | change n1's contract, re-add a row it cut, or edit its crates beyond call sites |
| `n6` fs-lower-crates (`feature/flat-deps/fs-lower-crates`) | its crates take the port from their caller — rows P412, P450, P481, P496, P510, P429, P470, P485, P538, P552 cut | this PR's crates call into them and pass the port they now require | change n6's contract, re-add a row it cut, or edit its crates beyond call sites |
| `n8` fs-code-restructuring (`feature/flat-deps/fs-code-restructuring`) | its crates take the port from their caller — rows P438 cut | this PR's crates call into them and pass the port they now require | change n8's contract, re-add a row it cut, or edit its crates beyond call sites |
| `n9` fs-changeset-crates (`feature/flat-deps/fs-changeset-crates`) | its crates take the port from their caller — rows P431, P520, P578, P513, P544, P562 cut | this PR's crates call into them and pass the port they now require | change n9's contract, re-add a row it cut, or edit its crates beyond call sites |
| `n10` fs-agent-backend-crates (`feature/flat-deps/fs-agent-backend-crates`) | its crates take the port from their caller — rows P414, P447, P571, P489, P503, P512, P472, P477, P480, P491, P540, P483 cut | this PR's crates call into them and pass the port they now require | change n10's contract, re-add a row it cut, or edit its crates beyond call sites |


## Draft PR contract

The first push of this PR (commit 2): the rows P573, P469, P448 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-deps-fs-workflow-recipes.txt` listing the Bazel targets of the crates it touches plus `//tools/flat-dependencies:guard_test`. `guard_test` is then **red** — it names each deleted row's edge as forbidden and unlisted — and that is the acceptance test this PR turns green.

## Green wave

**Wave:** 6 of 10
**Greenable independently:** once n1, n6, n8, n9, n10 are green: its crates call theirs
**Concurrent with:** the other wave-6 nodes
**Blocks:** n12, n13, n14, n15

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

- [x] Contract/`:api` surface named in § Responsibility (if any) — none added; the crates use n1's `tddy-fs-contract`
- [x] Each crate of § Flat-dependency classification: BUILD `deps`/`dev_deps` and Cargo deps switched, call sites threaded, tests on `tddy-fs-testing` / contract test constructors
- [x] Rows deleted from `allowlist.json` and `MAY_STAY`; guard green
- [ ] Guide § Metrics / § Allowlist numbers updated (rows before → after)

## Technical Changes

### State A (Current)

3 allowlist rows stand for edges from the crates above to `tddy-fs`; see the discovery companion for the items each crate uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; Cargo builds unchanged in behaviour.

### Delta

Same move for `tddy-workflow-recipes` (45 + 13 sites), `tddy-discovery`, `tddy-coding-subagent`.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit (the deleted rows' edges are forbidden), green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-deps-fs-workflow-recipes.txt` — the touched crates' own suites, green before (baseline) and after: the refactor changes no behaviour.

## Testing Plan

Bazel only, scoped: `bzacc bazel/acceptance/flat-deps-fs-workflow-recipes.txt` (the clean-env runner of the list plus the guard). CI runs cargo. Before every push: `rustfmt --check` on changed `.rs` files; `#![allow(unexpected_cfgs)]` in any crate that uses the `tddy_bazel_api` cfg.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no product behaviour changes; the guard is the acceptance test.
- **Contract part over `:api`** where a library for tests must implement the port (`tddy-fs-testing` may depend on libraries and contracts only).
- **Recipes hold the port** (`TddRecipe::new(fs)`; likewise `TddSmallRecipe`, `BugfixRecipe`, `GrillMeRecipe`, `MergePrRecipe`), and `resolve_workflow_recipe_from_cli_name(name, fs)` takes it. Alternative: an `fs` parameter on `WorkflowRecipe::create_hooks` / `read_primary_session_document_utf8` / the clarification gate. Rejected: that changes n10's trait and the engine and presenter that call it. `FreePromptingRecipe` and `ReviewRecipe` read nothing and stay unit structs.
- **`DiskFs` convenience forms are deleted**, not kept beside the `_on` forms; the `_on` names stay. Hooks take the port at construction, so `with_fs` is gone. Helpers that already took `fs` but passed `DiskFs` on now pass `fs` (production hands them `DiskFs`, so behaviour is the same).
- **`tddy-demo-vm-service` takes the port from its host** (`DemoVmState::fs`, contract dependency): it reads `demo-plan.md` and had no `tddy-fs` edge, so passing `DiskFs` would have added one.
- **Callers still holding a `tddy-fs` row pass `tddy_fs::DiskFs`** (agent-launch, coder, daemon-rpc, session-agents, session-lifecycle, session-files, sandbox-app, tools) until their own node.
- **Signature threading grows `tddy-discovery/src/subagent.rs` by 14 lines and `tddy-coder/src/run.rs` by 12** (rustfmt wrapping the longer type path and the extra argument); no new logic.
- **Off-Bazel crates** (`tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-e2e`, `tddy-livekit-compat-tests`): call sites changed by hand and grepped; their first compile is on CI (no cargo on the host). `Cargo.lock` is edited by hand.

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge
- [ ] Validate changes
- [ ] Wrap docs
