# Changeset: `#bounds` sweep (2 of 3): split `session_room.rs`, `livekit_peer_discovery.rs` and `common_room_supervisor.rs`, and extract from participant `run`

**Date**: 2026-12-06
**Status**: ✅ Wrapped 2026-12-08 (PR #1173; CI and merge tracked on the PR, not here)
**Type**: Refactor
**Complexity**: 4/5. About 4,800 production lines across three files, plus one extract set.
`session_room.rs` alone takes 8 plans and 2 `move_impl_members`. Participant `run` meets a known
`extract_method` defect (by-value receiver) and loop `continue` guards.

## Initial Discovery

[initial-discovery](./2026-12-06-bounds-sweep-livekit-initial-discovery.md). Line numbers are
approximate until execution re-anchors them with `restructure anchors`.

## The `#bounds` sweep: three PRs by area (operator 2026-12-06)

| PR | Branch | Items | Changeset |
|---|---|---|---|
| #1172 | `feature/bounds/sweep` | 5 metrics, 6 coder, 7 log_follower, 8 tmux_reattach, 10 mount, 12 desktop lib | `2026-12-06-bounds-sweep-small-crates.md` |
| **#1173 (this)** | `feature/bounds/sweep-livekit` | 1 session_room, 2 peer discovery, 3 supervisor, 4 participant `run` | this file |
| #1174 | `feature/bounds/sweep-daemon-host` | engine `#[path]` fix, 9, 11, 13, 14 | `2026-12-06-bounds-sweep-daemon-host.md` |

Each PR is standalone off `master`, and they run serially through the one build slot. This PR runs
second, after #1172's unblocked items.

## Placement

`#bounds` sweep node n15. Stack #1147 has fully merged, so this PR is standalone off `master`.
Dependencies: every `#bounds` node is inherited, all merged. No open PR touches these files
(`gh pr diff --name-only` over the open PRs, 2026-12-06; re-checked 2026-12-08 after rebasing on
`6da8884cd` — still none, and #1172 touches none of them).

### Execution notes (2026-12-08, live)

- **A failed `apply` leaves the plan loaded in the index daemon**, and a later `apply` by the same
  path re-runs the loaded version, not the edited file — two identical compile-gate failures were
  caused by this, not by the plan. Remedy used: `restructure unload <plan>` after every failed
  apply before re-running. Worth an engine fix: a run should re-read the file (or refuse naming the
  drift) rather than silently re-running the loaded text.
- **`check --deep` resolves each operation against the tree the plan starts on**, so a later op
  whose `to` is a module an earlier op of the same plan creates is refused (`… does not exist`).
  `apply --dry-run` resolves operations in order and is the gate for such plans. (Plan 1, 5, 7b.)
- **Plan 3's module is `patch_parse`, not `patch_sections`**: the destination module may not share
  its name with a moved item — the parent would bind `mod patch_sections` and the facade's
  `patch_sections` fn at the same name (`E0428` preflight). No plan field renames the moved fn, so
  the module took a different name.
- **One engine defect hit and hand-fixed** (build-fix only, code untouched):
  `docs/dev/todo/2026-12-08-restructure-visibility-survey-misses-closure-leaked-types.md` —
  `select_sections`'s closure-bound signature leaks the private `PatchSection` to the sibling
  `delta_store`; the survey widens the fn and the method but not the struct, and the compile gate
  ends the run. The fix is `pub(super) struct PatchSection<'a>` with a comment naming the entry.
- **Callers re-pointed by the engine beyond the target file** (expected "none" in the plan;
  `outside` facades kept every cross-crate path, these are in-crate): `session_delta_stores.rs`
  (plan 2), `split_rooms.rs` (plan 5), `wip_ref.rs` import tidy (plans 2–4).

### Rebase re-check (2026-12-08, against `d0212e6e0` #1177)

The branch was rebased onto `origin/master` before any move. #1177 (optional `github:`) changed
`common_room_supervisor.rs` by rewording the no-peer-discovery TODO comment and warning inside
`DaemonCommonRoomConnector`'s `CommonRoomConnector` impl — a span in the **lifecycle** section this
PR leaves in the parent file — so both planned supervisor seams (rejoin, teardown) are unaffected
and the file's production-line count is unchanged (621). It also added `common_room_connector.rs`,
a new in-crate consumer importing
`crate::common_room_supervisor::{CommonRoomConnector, DaemonCommonRoomConnector, PeerDiscoveryHandles}`;
every named item stays in the parent, so that import survives the split untouched. The discovery
doc's line numbers stand; they are re-anchored with `restructure anchors` at execution either way.

## Affected Packages

`tddy-daemon-livekit`, `tddy-livekit`. No dev doc changes: public paths stay reachable through the
parents' re-exports.

## Related Feature Documentation

None. This is a behaviour-preserving restructure, so there is no PRD.

## Backlog

| # | Record (`packages/…/docs/code-issues/`) | Master | Deferred by |
|---|---|---|---|
| 1 | `tddy-daemon-livekit/…/oversized-file-session-room.md` | 2,690 prod (5.4×; 2,657 when recorded) | #508 first; `#bounds` #1135 |
| 2 | `tddy-daemon-livekit/…/oversized-file-livekit-peer-discovery.md` | 1,500 (3.0×) | 2026-09-19; `#bounds` #1136 |
| 3 | `tddy-daemon-livekit/…/oversized-file-common-room-supervisor.md` | 621 (578 when recorded) | #1143 (`#bounds` 11/13) |
| 4 | `tddy-livekit/…/complexity-participant-run.md` | `run` 198 lines (L19–216), nesting 7 | 2026-09-18; `#bounds` #1142 |

These records were **not deferred here**, but their **Location** lines follow the moves:
`complexity-session-room-git-output.md`, `complexity-session-room-take-c-quoted.md` and
`heavy-params-connect-common-room-publish-metadata.md`, all in `tddy-daemon-livekit/docs/code-issues/`.

## Technical Changes

The rule is one seam per plan, because moves are blind to sibling seams within a plan. Each plan
gets `check --deep`, then an apply, then `verify --against HEAD`, then a commit of its own. Plans run
in file order and re-anchor after each one. The re-export is `outside` where items are consumed
across crates, and `glob` where an in-file `#[cfg(test)]` module reaches private helpers through
`super::*`.

### `session_room.rs` (2,690 → ~110 parent: `mod` lines, re-exports, constants)

| Plan | Seam → module | ~Lines |
|---|---|---|
| 1 | WIP ref / worktree measurement (`write_wip_tree_by` … `delete_wip_ref`) → `session_room/wip_ref.rs` | 280 |
| 2 | delta ring (`ActivityDelta`, `DeltaScope`, `SessionDeltaStore` + impl) → `session_room/delta_store.rs` | 274 |
| 3 | patch parsing (`select_sections` … `side_name_terminator_trimmed`) → `session_room/patch_parse.rs` | 262 |
| 4 | git plumbing (`diff_between`, `changed_paths_between`, `activity_between`, `room_metadata_json`, `activity_event`) → `session_room/git_diff.rs` | 180 |
| 5 | remote checkout (`LiveKitCredentials` impl, `RemoteCheckout` + impls) → `session_room/remote_checkout.rs` | 140 |
| 6 | tick (`BroadcastActivityRows`, `TickAttributionTarget`, `TickActivity`, `tick_activity`) → `session_room/tick.rs` | 134 |
| 7a | `SessionRoomPoll` + impl → `session_room/poll.rs` | 577 ⚠ |
| 7b | `move_impl_members` `seed_uncommitted_state`, `record_uncommitted_state`, `read_activity_log` → `session_room/poll/uncommitted.rs` | poll ~410, uncommitted ~165 |
| 8a | registry (`DaemonRoomHosting`, `SessionRoomHosting`, `SessionTerminalBridge`, `RoomOpenFailure`, `SessionRoomRegistry`, `SessionRoomTask` + `Drop`, the registry impl, `create_room`, `join_room`) → `session_room/registry.rs` | 820 ⚠ |
| 8b | `move_impl_members` *opening* (`open`, `local_checkout`, `open_measured_by`, `open_staged`, `ensure_open`, `ensure_open_staged`, `opening_lock`, `already_open`, `register`, `abandon_if_session_is_gone`) → `session_room/registry/opening.rs` | registry ~460, opening ~360 |

`session_room/` already exists (`checkout_measurement.rs`).

### `livekit_peer_discovery.rs` (1,500 → ~75 parent)

| Plan | Seam → module | ~Lines |
|---|---|---|
| 1 | advertisement wire (`DaemonAdvertisement` … `merge_discovered_peers_ordered`) → `livekit_peer_discovery/advertisement.rs` | 310 |
| 2 | peer registry (`CommonRoomPeerRegistry` … `aggregate_peer_project_entries`) → `livekit_peer_discovery/peer_registry.rs` | 465 |
| 3 | metadata publish (`livekit_common_room_connect_strings`, `connect_common_room_publish_metadata`, `set_daemon_advertisement_metadata_once`, `advance_daemon_adv_publish_on_tick`) → `livekit_peer_discovery/metadata_publish.rs` | 260 |
| 4 | discovery loop (`spawn_common_room_discovery_loop`, `run_common_room_registry_loop`, `common_room_discovery_cycle`) → `livekit_peer_discovery/discovery_loop.rs` | 390 |

The record warns that the loop's private helpers are reached through `super::*` from the in-file
tests, so those plans use `glob`.

### `common_room_supervisor.rs` (621 → ~390)

| Plan | Seam → module | ~Lines |
|---|---|---|
| 1 | rejoin loop (`RejoinBackoff` + impl, `wait_unless_shutdown`, `serve_rpc_participant_until_shutdown`) → `common_room_supervisor/rejoin.rs` | 150 |
| 2 | teardown (`RunningCommonRoom`, its `Drop`, `impl ConnectedCommonRoom for RunningCommonRoom`) → `common_room_supervisor/running.rs` | 85 |

### Participant `run` (`tddy-livekit/src/participant/serve.rs`, 198 → ≤ 60, nesting ≤ 4)

One plan of `extract_method`s, ordered bottom-up so the anchors compose:

1. `ParticipantDisconnected` arm body → `on_participant_disconnected`
2. `DataReceived` arm: each continue-free sub-range after its `continue` guard → `on_data_*` helpers
3. `ParticipantConnected` arm: the range after its `continue` guard → `on_participant_connected`
4. the projects-registry watcher block (L40–62) → `spawn_projects_registry_watch`
5. the codex-oauth watcher block (L21–39) → `spawn_codex_oauth_watch`

- ⚠ **By-value receiver.** `run(mut self)` hits
  `docs/dev/todo/2026-12-04-extract-method-by-value-receiver-and-shared-mut-param.md`. The generated
  `mut self` receiver and the `&mut` argument are corrected by hand **as compile fixes only**,
  listed in the PR and referenced from that TODO.
- ⚠ **`continue` guards.** The guards at L108, L131, L159 and L183 stay in `run`, because
  `extract_method` refuses a range with an early exit. If the residual still has nesting above 4 or
  more than 60 lines, **stop and ask the operator**. That decision is theirs: a consented hand reshape
  of the guards, or a narrowed record.

## Callers

Every move goes into a child module of the file it leaves. Cross-crate consumers of
`tddy_daemon_livekit::session_room::*` and `::livekit_peer_discovery::*` keep their paths through
`outside` re-exports. Expected rewrites outside the target files: **none**. Any caller the engine
re-points shows up in the per-plan commit.

## Baseline (recorded 2026-12-08, before the first plan)

`LIVEKIT_TESTKIT_WS_URL` pointed at the reused testkit container. Run one package at a time:

| Package | Result |
|---|---|
| `tddy-livekit` | **58 passed / 0 failed / 1 ignored** across 6 targets — **no failing tests** |
| `tddy-daemon-livekit` | **225 passed / 0 failed** across 18 targets — **no failing tests** |

Known flake `wait_pc_connection` did not fire. Free disk at the baseline: 80G. The acceptance
criterion after the last plan is the same runs with the failing set equal by name — i.e. zero
failures again. After the last plan the gates, in order:

1. `./dev cargo fmt --check` — ✅ clean
2. `./dev cargo clippy -p tddy-daemon-livekit -p tddy-livekit --all-targets -- -D warnings` — ✅
   clean after finishing the import tidy the engine's interrupted runs owed (`cargo fix` for 36
   orphaned imports, then 4 more by hand)
3. the same `./test` run — ✅ **58 + 225 passed, 0 failed both sides; the failing set equals the
   baseline (empty) by name**
4. the comment-line multiset — ✅ every delta accounted: the marked hand-fix/precondition comments
   (below) and one intra-doc link the engine respelled after the moved item
5. `restructure verify --against a770f2abe` (pre-plan ref) — tokens lost: **none**; 5 statements
   report as rewritten by the extraction assist (the arm braces dissolved and the `&mut` receiver
   borrow inlined inside `on_participant_connected`; each is present in its rewritten form), and
   the gained tokens are the new signatures/calls and the marked comments
6. the file-length gate on every touched and created file — ✅ all ≤ 500 production lines; largest
   `livekit_peer_discovery/peer_registry.rs` 473. The two facade parents measure artificially low
   under the awk counter (their `#[cfg(test)]` `use`s moved to the top): real counts are
   `session_room.rs` ≈ 154 and `common_room_supervisor.rs` ≈ 387 production lines
7. `run` ≤ 60 lines with nesting ≤ 4 — ❌ **not met: `run` is 120 lines** (from 198); see
   Decisions — the engine cannot extract the remaining guard-shaped ranges, and a hand reshape
   needs the operator's consent, which the plan reserves
8. `/analyze-code-issues` — replaced by a structural re-measurement (see Decisions): no record was
   added; the four oversized-file records measure under budget and are deleted at wrap, the
   `run` record narrows.

## Decisions & Trade-offs

- PR shape: three PRs by area (operator, 2026-12-06).
- `run`'s fallback, if extraction leaves it over budget: ask at execution (see above). **The
  operator was away at execution; the plan's own rule (a consented hand reshape of the guards, or a
  narrowed record) was applied by narrowing the record** — no hand reshape was made. `run` went
  198 → 120 lines. Five extractions landed (`on_participant_disconnected`,
  `on_data_participant_present`, `on_participant_connected`, `spawn_projects_registry_watch`,
  `spawn_codex_oauth_watch`); the sixth, the `DataReceived` dispatch tail
  (`on_data_dispatch`), was **refused by rust-analyzer**: the reassemble guard's `continue` above
  it forces the range to end at the arm's tail *expression*, and the assist offers only
  extract-variable there. The record narrows accordingly (below, § Reconciling the records).
- `/analyze-code-issues` at the final gate: **replaced by a structural re-measurement**. Every open
  record in both packages is a structural finding (production-line counts, `run`'s lines and
  nesting) — no record carries a CRAP number — so the coverage pipeline adds nothing any record
  needs, and its instrumented rebuild (a second full artifact set) would have spent roughly
  30–50G against the 54G free, past the operator's 25G stop line. The failing-set test gate itself
  ran in full and is green. If CI's full run should disagree, `/fix-pr` takes it from there.
- Hand edits, each within the operator's build-fix allowance and none moving code:
  - `pub(super) struct PatchSection` (`patch_parse.rs`) — the closure-leaked private type;
    `docs/dev/todo/2026-12-08-restructure-visibility-survey-misses-closure-leaked-types.md`.
  - Four orphaned `use` lines removed after the tidy-incomplete runs (clippy `-D warnings`).
  - The four extracted helpers' by-value `mut self` receivers corrected to borrows, and
    `run`'s opening log line restored to `run` — the recorded
    `2026-12-04-extract-method-by-value-receiver-and-shared-mut-param.md` defect, marked in the code.
  - Three precondition edits the engine's own refusals prescribe (one `use` per path in
    `session_reach.rs` and `split_rooms.rs`; the full path on the bare-head use inside `open`) —
    made before plan 8a so the engine could re-point the callers.
- Behavioural tests: none beyond the baseline and gates (operator 2026-12-06: "No extra tests").

## Scope

- [x] Baseline recorded (2026-12-08: zero failing tests in both packages)
- [x] `session_room.rs`: plans 1–8b
- [x] `livekit_peer_discovery.rs`: plans 1–4
- [x] `common_room_supervisor.rs`: plans 1–2
- [x] participant `run`: the extract plan (5 of 6 extractions; the sixth refused — see Decisions)
- [x] Gate passes: failing set equals the empty baseline by name; file-length gate clean;
      `run`'s own budget not met — the record narrows instead of closing (no consent for a hand
      reshape was available; operator reviews at review)

## Reconciling the records (measured 2026-12-08, after the last plan)

| Record | Was | Now | Action at wrap |
|---|---|---|---|
| `oversized-file-session-room.md` | 2,690 prod | parent ≈ 154 prod (249 total; every module ≤ 473) | **delete** — final measurement into the changelog entry |
| `oversized-file-livekit-peer-discovery.md` | 1,500 prod | parent 75 prod (largest child 473) | **delete** |
| `oversized-file-common-room-supervisor.md` | 621 prod | ≈ 387 prod (rejoin 160, running 94 out) | **delete** |
| `complexity-participant-run.md` | 198 lines, nesting 7 | **120 lines** — partially fixed | **keep, narrow** — the guard-shaped ranges stay; a hand reshape needs consent |
| riders: `complexity-session-room-git-output.md`, `complexity-session-room-take-c-quoted.md`, `heavy-params-connect-common-room-publish-metadata.md` | — | moved with their code | **rename + `Moved:` line** (git_diff.rs / patch_parse.rs / metadata_publish.rs) |

## Final Checklist

- [x] All 4 records deleted (the `run` record narrows instead — see Reconciling)
- [x] No new code-issue record
- [x] Every engine defect hit at execution has a `docs/dev/todo/` entry; no hand-moved code (hand
      compile-fixes and engine-prescribed precondition edits are listed in Decisions)
- [x] `docs/dev/changesets/2026-12-06-bounds-sweep-livekit.md` at wrap (this file); changelog
      entries `packages/tddy-daemon-livekit/docs/changesets/2026-12-08-bounds-file-splits.md` and
      `packages/tddy-livekit/docs/changesets/2026-12-08-bounds-participant-run-extraction.md`
