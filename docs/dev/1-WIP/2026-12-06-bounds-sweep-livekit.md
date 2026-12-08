# Changeset: `#bounds` sweep (2 of 3): split `session_room.rs`, `livekit_peer_discovery.rs` and `common_room_supervisor.rs`, and extract from participant `run`

**Date**: 2026-12-06
**Status**: 🚧 In Progress (plan approved by the operator 2026-12-06; execution started 2026-12-08 after the rebase)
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

1. `./dev cargo fmt --check`
2. `./dev cargo clippy -p tddy-daemon-livekit -p tddy-livekit --all-targets -- -D warnings`
3. the same `./test` run, with the failing set equal by name
4. the comment-line multiset
5. `restructure verify --against <pre-plan ref>`
6. the file-length gate on every touched and created file, all ≤ 500
7. `run` ≤ 60 lines with nesting ≤ 4
8. `/analyze-code-issues`, which must add no record

## Decisions & Trade-offs

- PR shape: three PRs by area (operator, 2026-12-06).
- `run`'s fallback, if extraction leaves it over budget: ask at execution (see above).
- Behavioural tests: none beyond the baseline and gates (operator 2026-12-06: "No extra tests").

## Scope

- [x] Baseline recorded (2026-12-08: zero failing tests in both packages)
- [ ] `session_room.rs`: plans 1–8b
- [ ] `livekit_peer_discovery.rs`: plans 1–4
- [ ] `common_room_supervisor.rs`: plans 1–2
- [ ] participant `run`: the extract plan
- [ ] Gate passes; records 1–4 deleted, with final measurements in the changelog entry; the three
      riders' Locations updated

## Final Checklist

- [ ] All 4 records deleted
- [ ] No new code-issue record
- [ ] Every engine defect hit at execution has a `docs/dev/todo/` entry; no hand-moved code
- [ ] `docs/dev/changesets/2026-12-06-bounds-sweep-livekit.md` at wrap
