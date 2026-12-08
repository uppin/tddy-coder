# Initial discovery: `#bounds` sweep (2 of 3): LiveKit

**Date**: 2026-12-06 · **Tree**: `origin/master` `6da8884cd` (rebased 2026-12-08; #1177 re-checked, see the changeset § Rebase re-check)
**Method**: text outlines only. No cargo and no rust-analyzer, because the build slot was held.

## Re-measurement (`/pr-wrap` 3.5 counter: lines before the first `#[cfg(test)]`)

| # | File | Recorded | Master (prod / whole) |
|---|---|---|---|
| 1 | `tddy-daemon-livekit/src/session_room.rs` | 2,657 | **2,690** / 2,785 |
| 2 | `tddy-daemon-livekit/src/livekit_peer_discovery.rs` | 1,500 | 1,500 / 2,355 |
| 3 | `tddy-daemon-livekit/src/common_room_supervisor.rs` | 578 | **621** / 1,201 |
| 4 | `tddy-livekit/src/participant/serve.rs` `run` | 198 lines, nesting 7 | 198 lines (L19–216), max indent 8 levels |

## `session_room.rs`: top-level spans

| Seam | Items | Lines | ~Size |
|---|---|---|---|
| WIP ref | `write_wip_tree_by` (L74), `seed_scratch_index_on`, `tick_delta`, `wip_ref_name`, `publish_wip_ref`, `delete_wip_ref` | ~20–302 | 280 |
| delta ring | `ActivityDelta` (L303), `DeltaScope`, `SessionDeltaStore` + impl (169) | 303–576 | 274 |
| patch parsing | `select_sections` (L577) … `side_name_terminator_trimmed` | 577–838 | 262 |
| git plumbing | `diff_between` (L839), `changed_paths_between`, `activity_between`, `room_metadata_json`, `activity_event` | 839–1018 | 180 |
| registry | `DaemonRoomHosting` impl (L1019) … `SessionRoomRegistry` impl (L1216, **539**), `create_room`, `join_room` | 1019–1837 | 820 |
| remote checkout | `LiveKitCredentials` impl (L1838), `RemoteCheckout` + `WorktreeSource` impl | 1838–1979 | 140 |
| tick | `BroadcastActivityRows` (L1980), `TickAttributionTarget`, `TickActivity`, `tick_activity` | 1980–2113 | 134 |
| poll | `SessionRoomPoll` (L2114) + impl (L2204, **458**) | 2114–2690 | 577 |

The methods of the two over-budget impls:

- `SessionRoomRegistry` (start lines): `new` 1217, `with_metrics` 1223, `open` 1251,
  `local_checkout` 1262, `open_measured_by` 1287, `open_staged` 1299, `ensure_open` 1384,
  `ensure_open_staged` 1397, `opening_lock` 1443, `already_open` 1459, `register` 1476,
  `abandon_if_session_is_gone` 1586, `delta_store` 1610, `activity_publisher` 1619,
  `agents_publisher` 1631, `hosts` 1641, `contains` 1662, `close` 1667, `close_for_worktree` 1724,
  `lock_rooms` 1749.
- `SessionRoomPoll`: `run` 2205, `finish_measured_tick` 2266, `announce` 2313,
  `seed_uncommitted_state` 2415, `record_uncommitted_state` 2467, `read_activity_log` 2549,
  `broadcast_activity_without_checkout` 2581, `broadcast_new_activity` 2585,
  `attribution_target` 2643, `held_back` 2674.

## `livekit_peer_discovery.rs`: top-level spans

`DaemonAdvertisement` L113 … `merge_discovered_peers_ordered` L336 (wire). `CommonRoomPeerRegistry`
Debug L391, impl L407 (157), `host_sighting_from_peer`, `peer_daemon_from_participant_fields`,
`remote_participant_to_peer`, `LiveKitEligibleDaemonSource` + `EligibleDaemonSource` impl,
`aggregate_peer_project_entries` L789 (registry). `spawn_common_room_discovery_loop` L848,
`livekit_common_room_connect_strings` L909, `connect_common_room_publish_metadata` L957,
`set_daemon_advertisement_metadata_once` L1022, `advance_daemon_adv_publish_on_tick` L1085,
`run_common_room_registry_loop` L1170 (199), `common_room_discovery_cycle` L1389 (112). The
record's seam A was closed by #632. This plan re-cuts its B and C with today's numbers.

## `common_room_supervisor.rs`: top-level spans

Lifecycle: `CommonRoomSupervisor`, `CommonRoomTarget`, `ConnectedCommonRoom`, `SupervisedCommonRoom`,
`CommonRoomSupervisorTask`, `PeerDiscoveryHandles`, `DaemonCommonRoomConnector` + its
`CommonRoomConnector` impl (L311, 72), all through L400. Rejoin: `RejoinBackoff` impl (L401),
`wait_unless_shutdown` (L425), `serve_rpc_participant_until_shutdown` (L456, 81). Teardown:
`RunningCommonRoom` (L537), `Drop` (L547), `ConnectedCommonRoom` impl (L584).

## Participant `run`: skeleton

L21–39 and L40–62 are two `if let … { tokio::spawn(async move { loop { … } }) }` watchers. L67 is
`while let Some(event) = self.events.recv().await { match event { … } }`, with arms
`ConnectionStateChanged`, `Connected`, `Disconnected`, `Reconnecting`, `Reconnected`,
`ParticipantConnected` (L89–123), `DataReceived` (L124–201), `ParticipantDisconnected` (L202–211)
and `_`. Loop `continue`s are at L108 (`ParticipantConnected`) and L131, L159, L183 (`DataReceived`).
The receiver is `mut self`.

## Engine state

- `#[path]` move defect: **neither crate has a `#[path]` module**.
- `docs/dev/todo/2026-12-04-extract-method-by-value-receiver-and-shared-mut-param.md` applies to `run(mut self)`.
- Anchor stall (`2026-12-05-restructure-anchors-server-stalled.md`): run `./run-index-daemon --warm`
  right before, and keep one daemon.
