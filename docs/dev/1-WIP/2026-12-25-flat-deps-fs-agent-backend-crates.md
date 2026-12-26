# Changeset: refactor(fs): inject the Fs port into agent-backend, service, github, projects and eight more

**Date**: 2026-12-25
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 4 — 12 crate(s), 12 allowlist row(s) cut, constructor/port threading across crate boundaries
**Snapshot mode:** full
**PR**: [#1380](https://github.com/uppin/tddy-coder/pull/1380) · **Branch**: `feature/flat-deps/fs-agent-backend-crates` · **Title**: `refactor(fs): inject the Fs port into agent-backend, service, github, projects and eight more (#flat-deps 10/15)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-25-flat-deps-fs-agent-backend-crates-initial-discovery.md).

## Affected Packages

- `packages/tddy-agent-backend` — deep_module
- `packages/tddy-coding-agent-specs` — deep_module
- `packages/tddy-fs` — deep_module
- `packages/tddy-github` — deep_module
- `packages/tddy-index-daemon` — deep_module
- `packages/tddy-livekit` — deep_module
- `packages/tddy-lsp-executor` — deep_module
- `packages/tddy-presenter` — deep_module
- `packages/tddy-projects` — deep_module
- `packages/tddy-sandbox-recipes` — deep_module
- `packages/tddy-service` — deep_module
- `packages/tddy-session-sync` — deep_module
- `packages/tddy-workflow-engine` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted
- `bazel/acceptance/flat-deps-fs-agent-backend-crates.txt` — this node's acceptance list

## Summary

Cuts 12 deep → deep edge(s) of the flat-dependency allowlist ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour. Same move for `tddy-agent-backend`, `tddy-coding-agent-specs`, `tddy-workflow-engine`, `tddy-presenter`, `tddy-sandbox-recipes`, `tddy-service`, `tddy-github`, `tddy-index-daemon`, `tddy-livekit`, `tddy-projects`, `tddy-session-sync`, `tddy-lsp-executor`.

## Background

The allowlist only shrinks (§ Allowlist). Baseline 2026-12-25: 661 rows (592 `P`, 69 `T`), 546 visible to the guard. This node is part of tranche 1 of `#flat-deps` — the leaf deep modules (`tddy-fs`, `tddy-git-exec`, `tddy-stdio`, `tddy-metrics`, `tddy-automations`), whose ports need no other module's port, plus the dead edges.

## Responsibility

- None new.
- Deleting the rows `P414`, `P447`, `P571`, `P489`, `P503`, `P512`, `P472`, `P477`, `P480`, `P491`, `P540`, `P483` from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py` (numbers never reused), and making the guard pass without them by cutting the edges.

## Boundaries

- No behaviour change: every existing test keeps its assertions; a test only changes where it builds a filesystem/program/endpoint.
- No new allowlist row, no class change in `crates.json` except a **new** row for a new part, no edge from a deep module to another's implementation, no edge from a library for tests to anything but libraries and contracts.
- Rows that `waits_for` `#1343`/`#1345`/`#1346` are not touched (tranche 3, after the `#bazel-rust-3` stack lands).
- Does not split oversized packages (rule 10 treatment `none`).

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P414` | `tddy-agent-backend` (deep_module) | `tddy-fs` | 8,692 / 6,071 |
| `P447` | `tddy-coding-agent-specs` (deep_module) | `tddy-fs` | 3,467 / 7,301 |
| `P571` | `tddy-workflow-engine` (deep_module) | `tddy-fs` | 1,462 / 1,125 |
| `P489` | `tddy-presenter` (deep_module) | `tddy-fs` | 3,733 / 1,379 |
| `P503` | `tddy-sandbox-recipes` (deep_module) | `tddy-fs` | 608 / 909 |
| `P512` | `tddy-service` (deep_module) | `tddy-fs` | 3,247 / 5,551 |
| `P472` | `tddy-github` (deep_module) | `tddy-fs` | 3,537 / 3,266 |
| `P477` | `tddy-index-daemon` (deep_module) | `tddy-fs` | 4,743 / 6,748 |
| `P480` | `tddy-livekit` (deep_module) | `tddy-fs` | 2,221 / 958 |
| `P491` | `tddy-projects` (deep_module) | `tddy-fs` | 899 / 2,021 |
| `P540` | `tddy-session-sync` (deep_module) | `tddy-fs` | 1,534 / 1,227 |
| `P483` | `tddy-lsp-executor` (deep_module) | `tddy-fs` | 1,042 / 1,977 |

Edges this node **adds**: only edges to a contract part or an `:api` (rule 11) — named per crate in its BUILD diff. It **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.

## Placement

**Streak:** `#flat-deps` — n10 of 15
**Unit:** stack `fs-contract` — position 5 of 10 (n1 · n6 · n8 · n9 · **n10** · n11 · n12 · n13 · n14 · n15)
**Base:** `feature/flat-deps/fs-changeset-crates`
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** its crates are called by nothing below it and call crates of n9, which now take the `Fs` from their caller

## Dependencies

What each node this PR depends on delivers that this PR consumes. These surfaces are **theirs to create**; implementing one here collides with the PR that owns it.

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` fs-contract (`feature/flat-deps/fs-contract`) | the contract part and test adapters — rows P425, P437, P451, P550, P554, P588, P589, P596, P494 cut | this PR's crates call into them and pass the port they now require | change n1's contract, re-add a row it cut, or edit its crates beyond call sites |
| `n6` fs-lower-crates (`feature/flat-deps/fs-lower-crates`) | its crates take the port from their caller — rows P412, P450, P481, P496, P510, P429, P470, P485, P538, P552 cut | this PR's crates call into them and pass the port they now require | change n6's contract, re-add a row it cut, or edit its crates beyond call sites |
| `n8` fs-code-restructuring (`feature/flat-deps/fs-code-restructuring`) | its crates take the port from their caller — rows P438 cut | this PR's crates call into them and pass the port they now require | change n8's contract, re-add a row it cut, or edit its crates beyond call sites |
| `n9` fs-changeset-crates (`feature/flat-deps/fs-changeset-crates`) | its crates take the port from their caller — rows P431, P520, P578, P513, P544, P562 cut | this PR's crates call into them and pass the port they now require | change n9's contract, re-add a row it cut, or edit its crates beyond call sites |


## Draft PR contract

The first push of this PR (commit 2): the rows P414, P447, P571, P489, P503, P512, P472, P477, P480, P491, P540, P483 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-deps-fs-agent-backend-crates.txt` listing the Bazel targets of the crates it touches plus `//tools/flat-dependencies:guard_test`. `guard_test` is then **red** — it names each deleted row's edge as forbidden and unlisted — and that is the acceptance test this PR turns green.

## Green wave

**Wave:** 5 of 10
**Greenable independently:** once n1, n6, n8, n9 are green: its crates call theirs
**Concurrent with:** the other wave-5 nodes
**Blocks:** n11, n12, n13, n14, n15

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

12 allowlist rows stand for edges from the crates above to `tddy-fs`; see the discovery companion for the items each crate uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; Cargo builds unchanged in behaviour.

### Delta

Same move for `tddy-agent-backend`, `tddy-coding-agent-specs`, `tddy-workflow-engine`, `tddy-presenter`, `tddy-sandbox-recipes`, `tddy-service`, `tddy-github`, `tddy-index-daemon`, `tddy-livekit`, `tddy-projects`, `tddy-session-sync`, `tddy-lsp-executor`.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit (the deleted rows' edges are forbidden), green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-deps-fs-agent-backend-crates.txt` — the touched crates' own suites, green before (baseline) and after: the refactor changes no behaviour.

## Testing Plan

Bazel only, scoped: `bzacc bazel/acceptance/flat-deps-fs-agent-backend-crates.txt` (the clean-env runner of the list plus the guard). CI runs cargo. Before every push: `rustfmt --check` on changed `.rs` files; `#![allow(unexpected_cfgs)]` in any crate that uses the `tddy_bazel_api` cfg.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no product behaviour changes; the guard is the acceptance test.
- **Contract part over `:api`** where a library for tests must implement the port (`tddy-fs-testing` may depend on libraries and contracts only).
- **`P477` kept (orchestrator rule "own programs keep their rows").** `tddy-index-daemon` builds its own binary (`src/main.rs`), which holds `DiskFs`; cutting the row means moving the bin into a `whole/` wiring part, which the program-whole-parts node does. The row and its `MAY_STAY` line are restored exactly as they were (same number). The library takes the port from its caller and names only `tddy-fs-contract`, so that node has only `main.rs` to move. 11 rows are cut, not 12.
- **Seam pattern (as n9).** Convenience forms that built a `DiskFs` are deleted and the `_on` names kept; functions without an `_on` form take the port as a parameter; long-lived types take `Arc<dyn Fs>` in their constructor. Callers that still hold a `tddy-fs` row pass `tddy_fs::DiskFs`; tests pass `tddy-fs-testing`'s.
- **`tddy-livekit`:** the two watched paths become `Option<Watched { fs, path }>`, so no participant constructor gains a parameter and a participant that watches nothing needs no filesystem.
- **`tddy-index-daemon`:** `CodeIndexPorts` gains `fs`; `serves_workspace`, `languages_served_at`, `host_supports*` and `WorkspaceIndex::new` take the port (`with_fs` removed).
- **Dev-dependencies added:** `tddy-fs-testing` to `tddy-tui-testkit` and `tddy-app-debug`.
- **Off-Bazel crates get their first compile on CI** (no cargo on this host): `tddy-daemon`, `tddy-daemon-rpc`, `tddy-session-lifecycle`, `tddy-telegram-control`, `tddy-e2e`, `tddy-livekit-compat-tests`. Their call sites were threaded and grepped for the removed names, not compiled.
- **Files already over 500 production lines grew by the threaded argument** (largest: `tddy-presenter/src/presenter/workflow_runner.rs` +16); none is split here (rule 10 treatment `none`). `tddy-coding-subagent/src/session.rs` would have crossed 500 and is kept at 500 with a private `disk()` helper.
- **Rebases:** the branch was rebased onto n9 twice (`5a5befd76`, then `aa5315517`), each followed by a leased push; all other pushes are fast-forwards.

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge
- [ ] Validate changes
- [ ] Wrap docs
