# Changeset: LiveKit reconnects and RPC rates on every listener are counted and recorded

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — five crates (tddy-metrics, tddy-daemon-livekit, tddy-daemon, tddy-desktop, tddy-metrics-store), registry decoupled from the listener, label-cardinality rules
**Streak**: `#bounds` 14/14 — `feature/bounds/connection-series`

## Initial Discovery

[2026-12-04-bounds-connection-series-initial-discovery.md](./2026-12-04-bounds-connection-series-initial-discovery.md) — Exploration 2 § tddy-metrics call sites and Exploration 4 § reconnect handling are the State A source.

## Prerequisites

| Entry | Verdict |
|---|---|
| `packages/tddy-daemon-livekit/docs/code-issues/oversized-file-livekit-peer-discovery.md` | **⚠ DURING.** Counting is one call per event site through a small `ConnectionCounters` helper; re-measure at wrap. Shared-file conflict with standalone n5. |

## Affected Packages

- **tddy-metrics**: new families, `listener` label, `DaemonMetrics::samples()` snapshot
- **tddy-daemon-livekit**: counting sites (discovery events, common-room join loop, session rooms, publish / set_metadata failures), rooms-connected gauge
- **tddy-daemon**: registry built whenever the store is on; instrumented local socket and agent sockets
- **tddy-desktop** (`src-tauri/src/lib.rs`): instrumented in-process service
- **tddy-metrics-store**: `DaemonMetricsSource`

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-04-bounds-connection-series.md](../../ft/daemon/1-WIP/PRD-2026-12-04-bounds-connection-series.md)
- [docs/ft/daemon/daemon-settings.md](../../ft/daemon/daemon-settings.md)
- [docs/ft/daemon/livekit-peer-discovery.md](../../ft/daemon/livekit-peer-discovery.md)

## Summary

New families `tddy_livekit_reconnects_total{room,phase}`, `tddy_livekit_joins_total{room,result}`,
`tddy_livekit_publish_failures_total{topic}`, `tddy_livekit_set_metadata_timeouts_total{room}`;
`tddy_rpc_requests_total` / durations gain `listener` and every serving path is instrumented (web, desktop,
LiveKit roster, local socket, agent sockets); `tddy_livekit_rooms_connected` is set from the open rooms.
`DaemonMetrics` exists whenever the metrics store is on, and `DaemonMetricsSource` records every family into
the store. `room` is the room kind (`common`, `session`, `terminal`), never a room name.

## Background

Reconnects and ListSessions volume in the 2026-12-04 incident were recovered only by grepping logs.
Desktop counts no RPC (`tddy-desktop/src-tauri/src/lib.rs:344` bare `MultiRpcService`); only the web
listener is instrumented (`tddy-daemon/src/server.rs:84-93`); no LiveKit event is counted; the registry
exists only with `metrics.listen` (`build_context.rs:102-105`).

## Responsibility

- The four LiveKit families and the `listener` label; `DaemonMetrics::{livekit_reconnect, livekit_join, livekit_publish_failed, livekit_set_metadata_timed_out, samples}`.
- Counting at each site in `tddy-daemon-livekit`; `set_livekit_rooms_connected` from the running rooms.
- Instrumentation of the four uninstrumented listeners.
- Registry lifetime decoupled from `metrics.listen`.
- `tddy_metrics_store::DaemonMetricsSource`.

## Boundaries

- No new tool (n13 already queries any series); no store schema change.
- No change to what reconnects or retries do (n11, n12).

## Placement

**Streak:** `#bounds` — n14 of 14
**Unit:** stack `limits` — position 9 of 9 (n1 · n2 · n8 · n9 · n10 · n11 · n12 · n13 · **n14**)
**Base:** `feature/bounds/metrics-tools` (n13)
**Why stacked:** plugs a source into n8's sampler; counts 0.12 SDK events (n2); Above n9–n13 for line order only.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n8` metrics-store | `MetricsSampler`, `SampleSource`, `Sample`, `MetricsStore` | `DaemonMetricsSource` implements `SampleSource`; acceptance test reads recorded counters back | change the store, sampler cadence or schema |
| `n2` livekit-upgrade | the workspace on livekit 0.12.2 | `RoomEvent::{Reconnecting, Reconnected, Disconnected}` as of 0.12 | bump or pin any livekit crate, or patch the SDK |

## Draft PR contract

First push: the new `DaemonMetrics` methods and families (registered, not yet fed), the `listener` label on
`RpcCall`, `DaemonMetricsSource` with `// TODO(connection-series): implement`, and the failing tests. Builds
clean.

## Green wave

**Wave:** 3 of 3
**Greenable independently:** after n8 (store round-trip) and n2 (event types) are green.
**Concurrent with:** n13
**Blocks:** none.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n8, n9, n10, n11, n12          n2 ⇒ n11, n12, n14
    n8 ⇒ n13, n14
    standalone: n3, n4, n5, n6, n7

## Scope

- [ ] Families + label
- [ ] LiveKit counting sites + rooms gauge
- [ ] Every listener instrumented
- [ ] Registry decoupled from the listener
- [ ] Store source

## Technical Changes

### State A

- `tddy-metrics/src/lib.rs` families (Exploration 2 § tddy-metrics); `rpc_completed` only via `InstrumentedRpcService` (`tddy-rpc/src/instrumented.rs`), wrapped only at `tddy-daemon/src/server.rs:84-93`.
- Uninstrumented: `common_room_supervisor.rs:445`, `tddy-daemon-kernel/src/agent_tool_sockets.rs:483`, `runtime/tasks.rs` `spawn_local_socket_server`, Desktop `lib.rs:344`.
- Reconnect logs only: `livekit_peer_discovery.rs:1265-1282`; join loop `common_room_supervisor.rs:433-490`.

### State B

- Every RPC served anywhere is counted with its `listener`; LiveKit connection churn is counted; the store records them each sample.

### Delta

- Files under Affected Packages; tests listed below.

## Implementation Milestones

- [ ] Families + label
- [ ] Counting sites
- [ ] Listener instrumentation + registry lifetime
- [ ] Store source

## Testing Plan

Event-to-counter mapping is unit-tested on a pure function in `tddy-daemon-livekit` (no LiveKit server);
listener instrumentation through the existing `metrics_endpoint_acceptance.rs` harness and a local-socket
call; the store source through a sampler tick into a temp store.

## Acceptance Tests

**tddy-metrics** — `packages/tddy-metrics/tests/connection_families.rs`
- `a_reconnect_cycle_counts_reconnecting_and_reconnected_once_each`
- `a_failed_and_a_successful_join_count_under_their_results`
- `rpc_calls_are_counted_per_listener`

**tddy-daemon-livekit** — `packages/tddy-daemon-livekit/src/connection_counters.rs` (unit)
- `room_events_map_to_their_reconnect_phases`
- `rooms_connected_follows_the_open_rooms`

**tddy-daemon** — `packages/tddy-daemon/tests/metrics_endpoint_acceptance.rs`
- `an_rpc_over_the_local_socket_is_counted_with_its_listener`
- `the_registry_exists_with_the_store_on_and_no_metrics_listener`

**tddy-metrics-store** — `packages/tddy-metrics-store/tests/daemon_metrics_source.rs`
- `a_sampler_tick_records_rpc_and_livekit_counters_into_the_store`

## Technical Debt & Production Readiness

_(populated during development)_

## Refactoring Needed

### From /validate-changes

_(none yet)_

### From /validate-tests

_(none yet)_

### From /validate-prod-ready

_(none yet)_

### From /analyze-clean-code

_(none yet)_

## Validation Results

### /validate-changes

_(not run)_

### /validate-tests

_(not run)_

### /validate-prod-ready

_(not run)_

### /analyze-clean-code

_(not run)_

## Decisions & Trade-offs

- **`room` = room kind** to bound label cardinality (one session room per session would grow without bound).
- **Desktop instrumentation** is the in-process `MultiRpcService` wrap; verify in pass 2 whether a Desktop-side test harness exists, else covered by the daemon-side listener tests and compile.

## TODO

- [x] Record initial discovery (`2026-12-04-bounds-connection-series-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [ ] Create failing acceptance tests
- [ ] Run acceptance tests (verify they fail)
- [ ] USER REVIEW — acceptance tests
- [ ] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p tddy-metrics`, `./test -p tddy-daemon-livekit`, `./test -p tddy-daemon`, `./test -p tddy-metrics-store`) — verify 100% pass
- [ ] Validate changes (/validate-changes)
- [ ] Refactor issues from change validation
- [ ] USER REVIEW — development complete
- [ ] Validate tests (/validate-tests)
- [ ] Refactor test issues
- [ ] Validate production readiness (/validate-prod-ready)
- [ ] Refactor production readiness issues
- [ ] Analyze code quality (/analyze-clean-code)
- [ ] Refactor code quality issues
- [ ] Final validation (/validate-changes)
- [ ] Linting and formatting (`cargo clippy -p tddy-metrics -- -D warnings`, `cargo clippy -p tddy-daemon-livekit -- -D warnings`, `cargo clippy -p tddy-daemon -- -D warnings`, `cargo clippy -p tddy-metrics-store -- -D warnings`, `cargo fmt --all --check`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
