# LiveKit reconnects and RPC rates on every listener are counted and recorded - PRD

**Date**: 2026-12-04
**PRD Type**: Enhancement
**Streak**: `#bounds` 13/13 (`feature/bounds/connection-series`)

## Affected Features

- [docs/ft/daemon/daemon-settings.md](../daemon-settings.md) — `## Prometheus metrics`: new families; the registry exists without a listener
- [docs/ft/daemon/livekit-peer-discovery.md](../livekit-peer-discovery.md) — reconnect and join accounting

## Summary

The daemon counts its connection churn and its RPC traffic everywhere, and the metrics store (n7)
records them:

- `tddy_livekit_reconnects_total{room,phase}` (reconnecting / reconnected / disconnected events),
  `tddy_livekit_joins_total{room,result}`, `tddy_livekit_publish_failures_total{topic}`,
  `tddy_livekit_set_metadata_timeouts_total{room}`;
- `tddy_rpc_requests_total` / durations gain a `listener` label and cover every serving path — the web
  listener (today the only one), Desktop's in-process service, the common-room LiveKit roster, the local
  socket and the agent tool sockets;
- `DaemonMetrics` exists whenever the metrics store is on, not only when `metrics.listen` is set, and the
  sampler records every counter family into the store.

## Background

The Desktop log showed reconnects jumping to ~300/h and ListSessions at 71k calls in 51 h — numbers
recovered only by grepping logs. Today Desktop counts no RPC at all and no LiveKit event is counted
anywhere; `set_livekit_rooms_connected` has no production caller.

## Proposed Changes

### What's Changing

- `tddy-metrics`: the new families; a `listener` label; a snapshot of counter/gauge values for the sampler.
- `tddy-daemon-livekit`: counting at discovery, the common-room participant loop, session rooms and
  publish/set_metadata failure sites; `tddy_livekit_rooms_connected` set from the running rooms.
- `tddy-daemon` / `tddy-desktop`: instrumented services on every listener; the registry decoupled from `metrics.listen`.
- `tddy-metrics-store` sampler: a `DaemonMetrics` source.

### What's Staying the Same

- Family names already published; the listener config.

## Impact Analysis

### Technical Impact

`tddy-metrics`, `tddy-daemon-livekit`, `tddy-daemon`, `tddy-desktop`, `tddy-metrics-store`. Label
cardinality bounded: `room` is the room kind (common / session / terminal), not the room name.

### User Impact

None in the UI; `/metrics` and the store carry the new series.

## Implementation Plan

One PR: families, counting sites, listener instrumentation, store source.

## Acceptance Criteria

- [ ] A LiveKit reconnect cycle increments the reconnecting and reconnected phases once each.
- [ ] A failed common-room join counts as `result="failed"`, a successful one as `"joined"`.
- [ ] An RPC served through Desktop's in-process service and one through the local socket are counted with their `listener`.
- [ ] With `metrics_store` on and no `metrics.listen`, the registry exists and the store records `tddy_rpc_requests_total`.
- [ ] `tddy_livekit_rooms_connected` follows the number of open rooms.

## References

- `docs/dev/1-WIP/2026-12-04-bounds-connection-series.md` (changeset)
