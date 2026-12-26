# Changeset: refactor(fs): inject the Fs port into session-activity, daemon-sandbox, daemon-livekit and five more

**Date**: 2026-12-25
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 4 — 8 crate(s), 8 allowlist row(s) cut, constructor/port threading across crate boundaries
**Snapshot mode:** full
**PR**: [#1384](https://github.com/uppin/tddy-coder/pull/1384) · **Branch**: `feature/flat-deps/fs-session-activity` · **Title**: `refactor(fs): inject the Fs port into session-activity, daemon-sandbox, daemon-livekit and five more (#flat-deps 14/15)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-25-flat-deps-fs-session-activity-initial-discovery.md).

## Affected Packages

- `packages/tddy-cli-sessions` — deep_module
- `packages/tddy-daemon-livekit` — deep_module
- `packages/tddy-daemon-sandbox` — deep_module
- `packages/tddy-fs` — deep_module
- `packages/tddy-host-roster` — deep_module
- `packages/tddy-sandbox-darwin` — deep_module
- `packages/tddy-sandbox-qemu` — deep_module
- `packages/tddy-session-activity` — deep_module
- `packages/tddy-session-agents` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted
- `bazel/acceptance/flat-deps-fs-session-activity.txt` — this node's acceptance list

## Summary

Cuts 8 deep → deep edge(s) of the flat-dependency allowlist ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour. Same move for `tddy-sandbox-darwin`, `tddy-sandbox-qemu`, `tddy-session-agents`, `tddy-daemon-sandbox`, `tddy-session-activity` (11,512: `none`), `tddy-cli-sessions`, `tddy-daemon-livekit`, `tddy-host-roster`. `session_agent_clone.rs` is already over budget (fs-port TODO): grow it by no line.

## Background

The allowlist only shrinks (§ Allowlist). Baseline 2026-12-25: 661 rows (592 `P`, 69 `T`), 546 visible to the guard. This node is part of tranche 1 of `#flat-deps` — the leaf deep modules (`tddy-fs`, `tddy-git-exec`, `tddy-stdio`, `tddy-metrics`, `tddy-automations`), whose ports need no other module's port, plus the dead edges.

## Prerequisites

- [`2026-11-27-fs-port-oversized-files-grown-while-over.md`](../todo/2026-11-27-fs-port-oversized-files-grown-while-over.md) — **⚠ DURING**: names `session_agent_clone.rs` / `svc_spawn_split_agent.rs` as over budget; this node grows neither by a line (pass the port through an existing parameter or struct field). Not resolved here.
- [`2026-12-25-flat-dependencies-split-order.md`](../todo/2026-12-25-flat-dependencies-split-order.md) — **⚠ DURING**: a package this node touches is over 10,000 lines; treatment `none` (rule 10) — the node adds signature threading only, net production lines ≈ 0, and the split stays with that entry.

## Responsibility

- None new.
- Deleting the rows `P498`, `P500`, `P518`, `P465`, `P516`, `P433`, `P458`, `P473` from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py` (numbers never reused), and making the guard pass without them by cutting the edges.

## Boundaries

- No behaviour change: every existing test keeps its assertions; a test only changes where it builds a filesystem/program/endpoint.
- No new allowlist row, no class change in `crates.json` except a **new** row for a new part, no edge from a deep module to another's implementation, no edge from a library for tests to anything but libraries and contracts.
- Rows that `waits_for` `#1343`/`#1345`/`#1346` are not touched (tranche 3, after the `#bazel-rust-3` stack lands).
- Does not split oversized packages (rule 10 treatment `none`).

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P498` | `tddy-sandbox-darwin` (deep_module) | `tddy-fs` | 399 / 1,185 |
| `P500` | `tddy-sandbox-qemu` (deep_module) | `tddy-fs` | 416 / 367 |
| `P518` | `tddy-session-agents` (deep_module) | `tddy-fs` | 7,184 / 3,563 |
| `P465` | `tddy-daemon-sandbox` (deep_module) | `tddy-fs` | 4,592 / 4,177 |
| `P516` | `tddy-session-activity` (deep_module) | `tddy-fs` | 11,512 / 15,448 |
| `P433` | `tddy-cli-sessions` (deep_module) | `tddy-fs` | 4,800 / 3,204 |
| `P458` | `tddy-daemon-livekit` (deep_module) | `tddy-fs` | 5,517 / 4,564 |
| `P473` | `tddy-host-roster` (deep_module) | `tddy-fs` | 2,696 / 2,344 |

Edges this node **adds**: only edges to a contract part or an `:api` (rule 11) — named per crate in its BUILD diff. It **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.

## Placement

**Streak:** `#flat-deps` — n14 of 15
**Unit:** stack `fs-contract` — position 9 of 10 (n1 · n6 · n8 · n9 · n10 · n11 · n12 · n13 · **n14** · n15)
**Base:** `feature/flat-deps/fs-worktree-service`
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** its crates are called by nothing below it and call crates of n13, which now take the `Fs` from their caller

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
| `n12` fs-daemon-kernel (`feature/flat-deps/fs-daemon-kernel`) | its crates take the port from their caller — rows P453, P452, P547, P555, P487, P505, P567 cut | this PR's crates call into them and pass the port they now require | change n12's contract, re-add a row it cut, or edit its crates beyond call sites |
| `n13` fs-worktree-service (`feature/flat-deps/fs-worktree-service`) | its crates take the port from their caller — rows P575, P475, P559, P523 cut | this PR's crates call into them and pass the port they now require | change n13's contract, re-add a row it cut, or edit its crates beyond call sites |


## Draft PR contract

The first push of this PR (commit 2): the rows P498, P500, P518, P465, P516, P433, P458, P473 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-deps-fs-session-activity.txt` listing the Bazel targets of the crates it touches plus `//tools/flat-dependencies:guard_test`. `guard_test` is then **red** — it names each deleted row's edge as forbidden and unlisted — and that is the acceptance test this PR turns green.

## Green wave

**Wave:** 9 of 10
**Greenable independently:** once n1, n6, n8, n9, n10, n11, n12, n13 are green: its crates call theirs
**Concurrent with:** the other wave-9 nodes
**Blocks:** n15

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

- [x] Contract/`:api` surface named in § Responsibility (if any): none new
- [x] Each crate of § Flat-dependency classification: BUILD `deps`/`dev_deps` and Cargo deps switched, call sites threaded, tests on `tddy-fs-testing` / contract test constructors
- [x] Rows deleted from `allowlist.json` and `MAY_STAY`; guard green (7 of 8; `P500` restored, see § Decisions)
- [x] Guide § Allowlist numbers updated (`P` rows 537 → 530; § Metrics is the dated baseline, unchanged)

## Technical Changes

### State A (Current)

8 allowlist rows stand for edges from the crates above to `tddy-fs`; see the discovery companion for the items each crate uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; Cargo builds unchanged in behaviour.

### Delta

Same move for `tddy-sandbox-darwin`, `tddy-sandbox-qemu`, `tddy-session-agents`, `tddy-daemon-sandbox`, `tddy-session-activity` (11,512: `none`), `tddy-cli-sessions`, `tddy-daemon-livekit`, `tddy-host-roster`. `session_agent_clone.rs` is already over budget (fs-port TODO): grow it by no line.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit (the deleted rows' edges are forbidden), green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-deps-fs-session-activity.txt` — the touched crates' own suites, green before (baseline) and after: the refactor changes no behaviour.

## Testing Plan

Bazel only, scoped: `bzacc bazel/acceptance/flat-deps-fs-session-activity.txt` (the clean-env runner of the list plus the guard). CI runs cargo. Before every push: `rustfmt --check` on changed `.rs` files; `#![allow(unexpected_cfgs)]` in any crate that uses the `tddy_bazel_api` cfg.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no product behaviour changes; the guard is the acceptance test.
- **Contract part over `:api`** where a library for tests must implement the port (`tddy-fs-testing` may depend on libraries and contracts only).

- **`P500` kept** (`tddy-sandbox-qemu` → `tddy-fs`): own program, cut by the program-whole-parts node. The row and its
  `MAY_STAY` line are restored exactly; the library takes the port and only `src/main.rs` builds `DiskFs`.
- **Seam**: a struct that outlives the call takes `fs` at construction; a free function takes it as a parameter. A
  convenience form that built `DiskFs` is deleted and its callers use the port form (`open_on`,
  `list_sessions_in_dir_on`, `delete_session_directory_on`, `record_answer_wait_on`, ...).
- **Callers in crates that still hold a `tddy-fs` row pass `tddy_fs::DiskFs`** until their own node.
- **`start_agent_tmux_session` / `start_agent_tmux_session_via_shell` take `AgentTmuxStart`**: the added `fs` parameter
  passed clippy's argument limit, and the struct already held every argument. Their two tests build the struct.
- **Off-Bazel crates** (`tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-daemon`, `tddy-telegram-control`,
  `tddy-e2e`, `tddy-livekit-compat-tests`) were typechecked and clippied through temporary BUILD files, since deleted;
  their tests did not run here. `tddy-desktop` was not compiled (one call site, `quit_flow.rs`): CI is its first build.
- **Left on `std::fs`**: `tddy-host-roster`'s `session_source.rs` sessions-dir listing and `session_owners.rs`
  `is_dir`, as before this change; they are not part of the cut edge.

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge (except `P500`, see § Decisions)
- [ ] Validate changes
- [ ] Wrap docs
