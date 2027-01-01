# flat-t4 n54g: the ACP mapping moves into `tddy-coder`, and `tddy-acp` goes (#flat-t4 54g)

**Type**: Refactor
**Complexity**: 1/5
**Snapshot mode:** full

## Responsibility

- `packages/tddy-acp/src/mapping.rs` becomes `packages/tddy-coder/src/acp_mapping.rs`, with its eight unit tests. `tddy-coder` is its
  only user.
- The crate `tddy-acp` is deleted: `mapping` is all it holds.
- No behaviour changes: not `tddy-coder --acp`, not the ACP-host bridge, no RPC.

## Rows cut

| Row | From | To | How |
|---|---|---|---|
| P68 | `tddy-coder` | `tddy-acp` | the target is gone; the module is in the caller |
| P4 | `tddy-acp` | `tddy-core` | the source is gone; `tddy-coder` has this edge already, as P77 |

P77 stays. It is n54h, which waits for the other rows of `tddy-coder`.

## What uses the crate today

By grep on `557d3bbc4`. Two manifests name it: `packages/tddy-coder/Cargo.toml` and `packages/tddy-coder/BUILD.bazel`. Three places in
code do:

| File | Item |
|---|---|
| `tddy-coder/src/acp_agent.rs:22` | `use tddy_acp::mapping::{execution_status_to_stop_reason, presenter_event_to_session_update, progress_event_to_session_update}` |
| `tddy-coder/src/acp_host.rs:85` | `tddy_acp::mapping::session_update_to_presenter_event(&args.update)` |
| comments: `acp_agent.rs:186`, `acp_host.rs:10`, `tddy-service/src/convert_acp.rs:3`, `:37`, `:63` | names only |

`tddy-acp` has no binary, no `tests/`, no README and no `docs/`. No script, installer or workflow file names it. `tddy-acp-stub` is
another crate, and stays.

## Boundaries

- Classes touched: `tddy-acp` (deep module, deleted), `tddy-coder` (deep module).
- It adds no edge from a deep module to the implementation of another, and no allowlist row. `tddy-coder` gains no dependency: it has
  `tddy-core` and `agent-client-protocol` (the same version and features) already.
- No external crate is added or removed.
- Not touched: `tddy-spawn`, `tddy-supervisor`, `tddy-remote-shell`, every proto, `run.rs`.
- Size (`lines.py`, production / tests): `tddy-acp` 68 / 108 → gone; `tddy-coder` 6,582 / 8,246 → about 6,651 / 8,354. None of
  _ground-softening_ or _sweep_ is needed.

## Placement

**Streak:** `#flat-t4`, node 54g
**Unit:** standalone
**Base:** `master`
**Branch:** `feature/flat-t4/coder-acp-mapping`
**Why standalone:** its need, #1625, is on `master`.

## Dependencies

It needs no open PR. Overlap with open PRs of the streak, from their branches on 2027-01-01: `Cargo.lock` with #1666. #1664, #1665 and
#1670 are planned only; they will probably meet this one in `Cargo.lock` and `crates.json`.

## Draft PR contract

- [x] Commit 1: this changeset.
- [x] Commit 2: `P4.json` and `P68.json` are deleted. `guard_test` was run and fails on exactly those edges.
- No stubs are pushed.

## Green wave

Any. One lane.

## Plan

### 1. The module moves, with the restructure engine

One operation:

```jsonl
{"op":"move_module_to_crate","anchor":<from `restructure anchors`>,"to":"packages/tddy-coder","reexport":"none"}
```

The five functions keep their names, visibility and signatures:

```rust
pub fn presenter_event_to_session_update(event: &PresenterEvent) -> Option<acp::SessionUpdate>;
pub fn progress_event_to_session_update(event: &ProgressEvent) -> Option<acp::SessionUpdate>;
pub fn clarification_permission_options(question: &ClarificationQuestion) -> Vec<acp::PermissionOption>;
pub fn execution_status_to_stop_reason(status: &ExecutionStatus) -> Option<acp::StopReason>;
pub fn session_update_to_presenter_event(update: &acp::SessionUpdate) -> Option<PresenterEvent>;
```

**Expect the engine's compile gate to fail.** Here the destination already depends on the origin, and the engine re-points a caller to
the destination's crate name: `tddy_coder::mapping::…` inside `tddy-coder`, which does not resolve
(`header.rs`, `repointed`; the gap is recorded in
`docs/dev/todo/2026-10-22-restructure-crate-move-reexport-none-repoints-an-existing-glob-facade-into-a-cycle.md`). This was read in the
engine's source, not run. The edits stay on disk after a failed gate. Then, by the Edit tool:

- the file is renamed with `git mv` to `acp_mapping.rs`, and its declaration in `lib.rs` is `pub mod acp_mapping;`
- the two callers name `crate::acp_mapping::…`
- a line that makes `tddy-coder` depend on itself, if the engine wrote one in `Cargo.toml` or `BUILD.bazel`, is removed

`restructure verify --against HEAD`, and `git diff -M`, must show the moved file with no changed line. If the engine refuses the
operation before it writes, `git mv` the file whole: that, too, leaves no moved line retyped. Say which it was in the PR.

### 2. The crate goes

- `packages/tddy-acp/` is deleted.
- Root `Cargo.toml` (`members`), root `BUILD.bazel` (`_ON_BAZEL`), `tools/flat-dependencies/crates.json` (its row).
- `tddy-coder/Cargo.toml` and `tddy-coder/BUILD.bazel` lose the dependency.
- `Cargo.lock` by `scripts/bazel-run.sh run --run_under=/usr/bin/env //:crates_repin`, never by hand. Its diff must be the package
  `tddy-acp` and one line of `tddy-coder`.
- `bazel/acceptance/daemon-kernel.txt` (two lines) and `bazel/acceptance/flat-ports-discovery-ports.txt` (one). The tests run in
  `//packages/tddy-coder:tddy-coder-unit`, which the second list and `agent-launch.txt` have.
- `LOCKED_ROWS` in `guard_test.py` is not edited: its rows that name `tddy-acp` stay as history.

### 3. What names it

- Comments: the two in `tddy-coder`, the three in `tddy-service/src/convert_acp.rs`, and the one above `tddy-model-registry` in
  `tddy-daemon/Cargo.toml`.
- `docs/ft/coder/acp-protobuf-rpc.md`, _Relationship to the JSON-RPC `--acp` agent_.
- `docs/dev/todo/2026-12-31-flat-t4-coder-rows-left.md`: its item goes, and the title says six.
  `docs/dev/todo/2026-12-30-flat-t4-core3-remaining-core-callers.md`: the row P4 goes.
  `docs/dev/todo/2026-08-16-models-agents-adjacent-findings.md`: it calls `packages/tddy-acp` the place to unify `acp.rs` and
  `codex_acp.rs`. Both are in `tddy-agent-backend`, so that is where the work is.
- Entries in `changesets/`, `changelog/` and `archive/` are history and stay.

### Tests to run before a push

`bazel test` on `//packages/tddy-coder:all` (with `test-fs_port`) and `//tools/flat-dependencies:all`. By name, the two suites that run
the code from outside: `//packages/tddy-integration-tests:test-acp_host_bridge_acceptance` and
`//packages/tddy-integration-tests:test-tddy_coder_acp_agent_acceptance`. The eight `acp_mapping` tests must be in the output of
`tddy-coder-unit`. `tddy-service` and `tddy-daemon` change in comments only; CI builds them.

## Decisions

- **Delete the crate; condition 1 of the orchestrator holds.** `lib.rs` says that the session-host bridge uses `mapping` too. It does,
  and the bridge is `tddy_coder::acp_host::AcpHostBridge`: a module of `tddy-coder`, not of the daemon or a session crate. After the
  move it calls `crate::acp_mapping`, so no crate gains an edge to `tddy-coder`. Outside `tddy-coder`, only
  `tddy-integration-tests/tests/acp_host_bridge_acceptance.rs` uses the bridge, and it depends on `tddy-coder` today. No production code
  starts the bridge; its own documentation says so. The `TddyRemote` and `AcpService` streams do not use `mapping`: `tddy-service` has
  its own conversion to the protobuf types, `convert_acp.rs`.
- **Condition 2 is met already.** #1625 moved `provider_agent.rs` to `tddy-model-registry/src/provider_agent.rs` and its suite to
  `tddy-model-registry/tests/provider_agent_acceptance.rs`, which two acceptance lists run. Nothing of them is left in `tddy-acp`, and
  this PR does not touch them.
- **The move is made by the engine, with the callers corrected by hand.** The orchestrator asked for the engine. The moved code is not
  retyped in either of the two ways of step 1. Repairing the engine for a destination that depends on the origin is its own work, and is
  recorded.
- **No `:api` and no library instead.** `mapping` is pure, so it could be a library part. One crate uses it, and a part has a cost in
  four manifests.
- **`acp_mapping`, not `mapping`.** At the root of `tddy-coder`, beside `acp_agent` and `acp_host`, `mapping` says nothing.
- **The module is `pub`.** `clarification_permission_options` has no caller but its two tests; a `TODO(acp)` in `acp_agent.rs` waits for
  it. In a private module it would be dead code and fail the lint. It is `pub` today, so nothing widens and no test is dropped.
- **It keeps `tddy_core::` in its imports.** `ClarificationQuestion` and `ProgressEvent` are in `tddy-workflow` and `ExecutionStatus` is
  in `tddy-graph`, both contracts, but `PresenterEvent` and `ActivityEntry` are in `tddy-presenter`, a deep module with no `:api`. The
  file cannot leave `tddy-core` now; n54h repoints it with the rest of the crate.
- **Self-review of the contract (2027-01-01):** commit 2 deletes two files. `guard_test` then names two edges and no other: `tddy-acp` to
  `tddy-core`, and `tddy-coder` to `tddy-acp`; the three other targets of `//tools/flat-dependencies` pass. Steps 1 and 2 end both.
  Neither row is its own cascade, so none is left out. Not proven until `/green`: what the engine does with this move, and the repin.

## TODO

- [ ] Step 1, and the plan's result in the PR.
- [ ] Step 2, with the repin.
- [ ] Step 3.
- [ ] Guard green with the two rows gone; the tests above.
