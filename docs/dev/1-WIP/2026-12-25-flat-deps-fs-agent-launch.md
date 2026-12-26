# Changeset: refactor(fs): inject the Fs port into agent-launch, coder, tools and session-split

**Date**: 2026-12-25
**Status**: 🚧 In Progress
**Type**: Refactor
**Complexity**: 4 — 4 crate(s), 4 allowlist row(s) cut, constructor/port threading across crate boundaries
**Snapshot mode:** full
**PR**: [#1385](https://github.com/uppin/tddy-coder/pull/1385) · **Branch**: `feature/flat-deps/fs-agent-launch` · **Title**: `refactor(fs): inject the Fs port into agent-launch, coder, tools and session-split (#flat-deps 15/15)`

## Initial Discovery

Full codebase exploration that grounded this plan: [initial-discovery.md](./2026-12-25-flat-deps-fs-agent-launch-initial-discovery.md).

## Affected Packages

- `packages/tddy-agent-launch` — deep_module
- `packages/tddy-coder` — deep_module
- `packages/tddy-fs` — deep_module
- `packages/tddy-session-split` — deep_module
- `packages/tddy-tools` — deep_module
- `tools/flat-dependencies` — `allowlist.json` and `guard_test.py` `MAY_STAY`: the rows below deleted
- `bazel/acceptance/flat-deps-fs-agent-launch.txt` — this node's acceptance list

## Summary

Cuts 4 deep → deep edge(s) of the flat-dependency allowlist ([`docs/dev/guides/flat-dependencies.md`](../guides/flat-dependencies.md) § The rule) without changing behaviour. Same move for `tddy-coder`, `tddy-tools`, `tddy-session-split` (`svc_spawn_split_agent.rs` over budget: grow it by no line), `tddy-agent-launch` (34,711: `none`). After this node every visible `→ tddy-fs` row is gone; `tddy-session-lifecycle` / `tddy-daemon-rpc` rows wait for `#1343`/`#1345` and belong to tranche 3.

## Background

The allowlist only shrinks (§ Allowlist). Baseline 2026-12-25: 661 rows (592 `P`, 69 `T`), 546 visible to the guard. This node is part of tranche 1 of `#flat-deps` — the leaf deep modules (`tddy-fs`, `tddy-git-exec`, `tddy-stdio`, `tddy-metrics`, `tddy-automations`), whose ports need no other module's port, plus the dead edges.

## Prerequisites

- [`2026-11-27-fs-port-oversized-files-grown-while-over.md`](../todo/2026-11-27-fs-port-oversized-files-grown-while-over.md) — **⚠ DURING**: names `session_agent_clone.rs` / `svc_spawn_split_agent.rs` as over budget; this node grows neither by a line (pass the port through an existing parameter or struct field). Not resolved here.
- [`2026-12-25-flat-dependencies-split-order.md`](../todo/2026-12-25-flat-dependencies-split-order.md) — **⚠ DURING**: a package this node touches is over 10,000 lines; treatment `none` (rule 10) — the node adds signature threading only, net production lines ≈ 0, and the split stays with that entry.

## Responsibility

- None new.
- Deleting the rows `P442`, `P564`, `P533`, `P418` from `tools/flat-dependencies/allowlist.json` **and** their `MAY_STAY` lines in `tools/flat-dependencies/guard_test.py` (numbers never reused), and making the guard pass without them by cutting the edges.

## Boundaries

- No behaviour change: every existing test keeps its assertions; a test only changes where it builds a filesystem/program/endpoint.
- No new allowlist row, no class change in `crates.json` except a **new** row for a new part, no edge from a deep module to another's implementation, no edge from a library for tests to anything but libraries and contracts.
- Rows that `waits_for` `#1343`/`#1345`/`#1346` are not touched (tranche 3, after the `#bazel-rust-3` stack lands).
- Does not split oversized packages (rule 10 treatment `none`).

## Flat-dependency classification & edges (planning rules 1, 10, 11)

| Row | From (class) | To | From prod / tests lines (master) |
|---|---|---|---|
| `P442` | `tddy-coder` (deep_module) | `tddy-fs` | 6,285 / 8,946 |
| `P564` | `tddy-tools` (deep_module) | `tddy-fs` | 6,351 / 7,700 |
| `P533` | `tddy-session-split` (deep_module) | `tddy-fs` | 4,078 / 2,358 |
| `P418` | `tddy-agent-launch` (deep_module) | `tddy-fs` | 34,711 / 20,399 |

Edges this node **adds**: only edges to a contract part or an `:api` (rule 11) — named per crate in its BUILD diff. It **adds no edge from a deep module to the implementation of another** and **adds no allowlist row**.

## Placement

**Streak:** `#flat-deps` — n15 of 15
**Unit:** stack `fs-contract` — position 10 of 10 (n1 · n6 · n8 · n9 · n10 · n11 · n12 · n13 · n14 · **n15**)
**Base:** `feature/flat-deps/fs-session-activity`
**Snapshot mode:** full — the worktree builds Rust normally
**Why stacked:** its crates are called by nothing below it and call crates of n14, which now take the `Fs` from their caller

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
| `n14` fs-session-activity (`feature/flat-deps/fs-session-activity`) | its crates take the port from their caller — rows P498, P500, P518, P465, P516, P433, P458, P473 cut | this PR's crates call into them and pass the port they now require | change n14's contract, re-add a row it cut, or edit its crates beyond call sites |


## Draft PR contract

The first push of this PR (commit 2): the rows P442, P564, P533, P418 deleted from `allowlist.json` and `MAY_STAY`, and `bazel/acceptance/flat-deps-fs-agent-launch.txt` listing the Bazel targets of the crates it touches plus `//tools/flat-dependencies:guard_test`. `guard_test` is then **red** — it names each deleted row's edge as forbidden and unlisted — and that is the acceptance test this PR turns green.

## Green wave

**Wave:** 10 of 10
**Greenable independently:** once n1, n6, n8, n9, n10, n11, n12, n13, n14 are green: its crates call theirs
**Concurrent with:** the other wave-10 nodes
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

4 allowlist rows stand for edges from the crates above to `tddy-fs`; see the discovery companion for the items each crate uses.

### State B (Target)

None of those edges exist in the Bazel graph; `guard_test` passes with the rows deleted; Cargo builds unchanged in behaviour.

### Delta

Same move for `tddy-coder`, `tddy-tools`, `tddy-session-split` (`svc_spawn_split_agent.rs` over budget: grow it by no line), `tddy-agent-launch` (34,711: `none`). The `→ tddy-fs` rows that remain are listed under § Decisions & Trade-offs.

## Acceptance Tests

- `//tools/flat-dependencies:guard_test` — red on the contract commit (the deleted rows' edges are forbidden), green when every edge is cut.
- `//tools/flat-dependencies:lines_test` — stays green.
- Every `test` line of `bazel/acceptance/flat-deps-fs-agent-launch.txt` — the touched crates' own suites, green before (baseline) and after: the refactor changes no behaviour.

## Testing Plan

Bazel only, scoped: `bzacc bazel/acceptance/flat-deps-fs-agent-launch.txt` (the clean-env runner of the list plus the guard). CI runs cargo. Before every push: `rustfmt --check` on changed `.rs` files; `#![allow(unexpected_cfgs)]` in any crate that uses the `tddy_bazel_api` cfg.

## Decisions & Trade-offs

- **Type Refactor, no PRD**: no product behaviour changes; the guard is the acceptance test.
- **Contract part over `:api`** where a library for tests must implement the port (`tddy-fs-testing` may depend on libraries and contracts only).
- **Seam (`[G]`).** The port is a `fs` parameter (`&dyn Fs`, or `&Arc<dyn Fs>` where an owned handle is kept) or the host struct's `self.fs`; no global and no new library part. Structs that implement traits gained an `fs` field (`SplitSessions`, `SessionSshKeyHandler`, `HostSplitSessionPointers`, `PermissionServer`, `SessionConnectionService`, `CoderSessionToolExecutor`, among others). Alternative: a process-wide filesystem, rejected as a hidden dependency.
- **Wrapper pairs collapsed (`[G]`)** where the convenience wrapper only supplied `DiskFs`; callers call the `_on` function.
- **Two `Default` impls removed (`[G]`)**: `HostSessionSockets` and `PermissionServer` now take the filesystem in `new`. `FollowOffset` keeps the port only when it is persisted.
- **`#[allow(clippy::too_many_arguments)]`** on the functions the added parameter took past 7 (already used in the repository). Alternative: parameter structs, rejected as a redesign inside a no-behaviour-change PR.
- **Callers that keep a `tddy-fs` row, and wiring crates, pass `DiskFs`** (`tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-telegram-control`, `tddy-daemon`, the binaries, the demo). `tddy-demo` gained a `tddy-fs` dependency (class `wiring`).
- **Off-Bazel crates** (`tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-daemon`, `tddy-telegram-control`, `tddy-e2e`, `tddy-livekit-compat-tests`) were typechecked and clippy-checked through temporary BUILD files, deleted afterwards. Test targets those files could not build (`CARGO_BIN_EXE_*`, cargo features, `include!` paths) get their first compile on CI: `relay_runtime_acceptance`, `removed_agent_config_acceptance`, `session_chaining_phase2_acceptance`, `telegram_chain_workflow_dispatch_acceptance`, `livekit_terminal_rpc`, `terminal_service_livekit`.
- **Known baseline failures, not touched**: `tddy-agent-launch` `back_channel_shell_acceptance` (no zsh on this host); `tddy-tools` `session_action_pipeline_integration` (EPIPE race, fixed on master by `#1397` / `c1fd330de`, which this stack's base predates).
- **`tddy-fs` rows that stay**: `P461` (`tddy-daemon-rpc`, waits `#1345`), `P527` (`tddy-session-lifecycle`, waits `#1343`), `P556` (`tddy-telegram-control`, waits `#1346`), `P477`, `P500`, `P505`, `P552` (own programs: index daemon, sandbox QEMU, sandbox runner, supervisor), `P569` (`tddy-work-queue`, not in this streak's cuts), `T60` (`tddy-core`, test-only).
- **Rows before → after**: 530 → 526 `P`, 68 → 68 `T`; `tddy-fs` production fan-in from deep modules 12 → 8.

## TODO

- [x] Record initial discovery
- [x] Create changeset
- [x] Create failing acceptance tests (rows deleted; guard red)
- [x] Run acceptance tests (verify they fail)
- [x] Decision recorded — acceptance tests self-reviewed against this changeset (6e waived by the orchestrator; self-review recorded in the PR)
- [x] TDD Green — cut every edge
- [ ] Validate changes
- [ ] Wrap docs
