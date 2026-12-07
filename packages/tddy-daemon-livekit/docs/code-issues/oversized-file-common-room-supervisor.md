# oversized-file: common_room_supervisor.rs

**Location:** `packages/tddy-daemon-livekit/src/common_room_supervisor.rs`
**Category:** oversized-file
**Detected:** 2026-12-05 — `/pr-wrap` file-length gate on #1143 (`#bounds` 11/13), production lines counted before the first `#[cfg(test)]` with the gate's awk counter
**Metrics:** **578 production lines** · budget 500 · **1.2× over**
**Restructure:** required — split the supervisor lifecycle from the rejoin loop and the drop/disconnect teardown, not applied
**Status:** Open — regressed 2026-12-06 (+43 in #1145, `#bounds` 13/13; the participant's counting and the instrumented wrap); regressed 2026-12-05 (+41 in #1143, `#bounds` 11/13; the `RunningCommonRoom` drop the node owns); **unclaimed** · pre-existing overage (537 at the PR's merge-base) grown by required behaviour. Deferred to the #bounds sweep node (operator 2026-12-05)

## Measurement history

| Run | Production lines | Note |
|---|---|---|
| 2026-12-05 | 537 → 578 (+41) | #1143 (`#bounds` 11/13): `Drop for RunningCommonRoom` (shutdown flag, aborting both task handles, closing the discovery room on the current runtime) replaces the empty TODO body. First record for this file; it was already over budget before this PR |
| 2026-12-06 | 578 → 621 (+43) | #1145 (`#bounds` 13/13): the RPC participant's join counting, the instrumented roster wrap (`livekit` listener) and the connector's metrics/open-rooms handles; `PeerDiscoveryHandles` gains the two counting fields. Deferred to the #bounds sweep node (operator 2026-12-05) |
| 2026-12-06, #1177 gate | 621 → 621 (0) | #1177 (optional `github:`): only the no-peer-discovery warning text is reworded (it now names a common room gained at runtime as the cause); the connector factory it implies lives in the new `common_room_connector.rs`. Unchanged, still over; the split stays deferred to the #bounds sweep node (operator: no restructuring in this PR) |

## What the gate found

Production lines are counted before the first `#[cfg(test)]`. The file holds the common-room target resolution, the supervisor task, the connector that joins the room, the RPC participant rejoin loop with its backoff, and the running room's disconnect/drop teardown.

## Why it matters here

Every `#bounds` LiveKit node touches this file's neighbourhood, so growth here compounds across the stack. The drop teardown is small and cohesive; the size is the accumulated lifecycle, not this PR's addition alone.

## What would close it

Extract the rejoin loop (`serve_rpc_participant_until_shutdown`, `RejoinBackoff`, `wait_unless_shutdown`) and the `RunningCommonRoom` teardown into sibling modules under `/code-restructuring`, with the same green before and after. Deferred to the #bounds sweep node (operator 2026-12-05).

## Verified by hand

2026-12-05: counted with the `/pr-wrap` gate's awk counter (lines before the first `#[cfg(test)]`) at the PR merge-base (537) and at HEAD (578); the +41 is the `Drop` impl and its comments, verified in the diff. No CRAP/coverage run was made for this record — line count only.
