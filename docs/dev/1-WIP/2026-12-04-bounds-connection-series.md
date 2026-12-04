# Changeset: LiveKit reconnects and RPC rates on every listener are counted and recorded

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 4 — five crates (tddy-metrics, tddy-daemon-livekit, tddy-daemon, tddy-desktop, tddy-metrics-store), registry decoupled from the listener, label-cardinality rules
**Streak**: `#bounds` 13/13 — `feature/bounds/connection-series`
**PR**: #1145 — https://github.com/uppin/tddy-coder/pull/1145
**Streak PRs**: n1 #1131 · n2 #1134 · n3 #1135 · n4 #1136 · n5 #1137 · n6 #1138 · n7 #1139 · n8 #1140 · n9 #1141 · n10 #1142 · n11 #1143 · n12 #1144 · n13 #1145 (n2 livekit-upgrade #1133 dropped 2026-12-04)

## Initial Discovery

[2026-12-04-bounds-connection-series-initial-discovery.md](./2026-12-04-bounds-connection-series-initial-discovery.md) — Exploration 2 § tddy-metrics call sites and Exploration 4 § reconnect handling are the State A source.

## Prerequisites

| Entry | Verdict |
|---|---|
| `packages/tddy-daemon-livekit/docs/code-issues/oversized-file-livekit-peer-discovery.md` | **⚠ DURING.** Counting is one call per event site through a small `ConnectionCounters` helper; re-measure at wrap. Shared-file conflict with standalone n4. |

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

- `tddy_metrics::{listeners, LiveKitRoomKind, ReconnectPhase, JoinResult, MetricSample}`, `RpcCall::listener`, `DaemonMetrics::{livekit_reconnect, livekit_join, livekit_publish_failed, livekit_set_metadata_timed_out, samples}` and the four LiveKit families; `listener` in the RPC families' labels.
- `tddy_rpc::InstrumentedRpcService::new(inner, metrics, listener)`; the web listener passes `listeners::WEB`; instrumentation of the four uninstrumented listeners (Desktop, LiveKit roster, local socket, agent sockets).
- `tddy_daemon_livekit::connection_counters::{reconnect_phase_of, OpenRooms, OpenRoom}` and counting at each LiveKit site; `tddy_livekit_rooms_connected` from `OpenRooms`.
- `tddy_daemon::runtime::daemon_metrics_for` — the registry exists when the store is on, listener or not.
- `tddy_metrics_store::DaemonMetricsSource`, added to the daemon's sampler.

## Boundaries

- No new tool (n12 already queries any series); no store schema change.
- No change to what reconnects or retries do (n10, n11).

## Placement

**Streak:** `#bounds` — n13 of 13
**Unit:** stack `limits` — position 8 of 8 (n1 · n7 · n8 · n9 · n10 · n11 · n12 · **n13**)
**Base:** `feature/bounds/metrics-tools` (n12)
**Why stacked:** plugs a source into n7's sampler. Above n8–n12 for line order only. (Counts livekit 0.7.47's events — the n2 upgrade was dropped.)

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n7` (#1139) metrics-store | `MetricsSampler`, `SampleSource`, `Sample`, `MetricsStore` | `DaemonMetricsSource` implements `SampleSource`; acceptance test reads recorded counters back | change the store, sampler cadence or schema |

## Draft PR contract

First push: the new `DaemonMetrics` methods and families (registered, not yet fed), the `listener` label on
`RpcCall`, `DaemonMetricsSource` with `// TODO(connection-series): implement`, and the failing tests. Builds
clean.

## Green wave

**Wave:** 3 of 3
**Greenable independently:** after n7 (store round-trip) is green.
**Concurrent with:** n12
**Blocks:** none.

The streak's real dependency edges (behaviour needs marked `⇒`):

    n1 ⇒ n7, n8, n9, n10, n11          n7 ⇒ n12, n13
    standalone: n2, n3, n4, n5, n6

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

## Implementation guide (for the implementer)

Written for an implementer who has not seen the planning. Fill the `TODO(connection-series)` bodies; do
not rename or re-shape the surface. Build tight (`CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_TEST_DEBUG=0`), cargo through `./dev`.

1. **Families** — `packages/tddy-metrics/src/lib.rs`. Register four `Family<…, Counter>` in `new`:
   `tddy_livekit_reconnects_total{room,phase}`, `tddy_livekit_joins_total{room,result}`,
   `tddy_livekit_publish_failures_total{topic}`, `tddy_livekit_set_metadata_timeouts_total{room}` (label
   values: `common|session|terminal`, `reconnecting|reconnected|disconnected`, `joined|failed`). Add
   `listener` to `RpcLabels` (filled from `RpcCall::listener`). Fill the four methods.
2. **`samples()`** — walk the families you hold (the registry has no iteration API; keep the families as
   fields and read them: `Family::get_or_create(..).get()` for each label set you have seen — keep a
   `Mutex<BTreeSet<labels>>` per family, or encode and parse `encode()` text). Each sample: name, labels
   in declaration order, value, `counter: true` for `*_total`. Include `tddy_rpc_requests_total`,
   `tddy_livekit_*`, `tddy_sessions_active`, `tddy_livekit_rooms_connected`.
   → `./dev cargo test -p tddy-metrics --test connection_families`
3. **LiveKit sites** — `packages/tddy-daemon-livekit/src/connection_counters.rs`: `reconnect_phase_of`
   maps `RoomEvent::{Reconnecting, Reconnected, Disconnected{..}}`; `OpenRooms` keeps an `AtomicI64`,
   `opened()` increments and sets the gauge, `OpenRoom::drop` decrements and sets it. Call sites (each
   takes the runtime's `Option<Arc<DaemonMetrics>>` — thread it from `DaemonSessionHost` the way
   `with_metrics` already reaches `tddy-agent-launch`):
   - `livekit_peer_discovery.rs:1265-1282` (reconnect events, `Common`); the discovery connect result
     (`:847-893`) → `livekit_join(Common, …)`; `advance_daemon_adv_publish_on_tick`'s timeout → 
     `livekit_set_metadata_timed_out(Common)`;
   - `common_room_supervisor.rs` rejoin loop (`:433-490`) → `livekit_join`; `OpenRooms::opened()` held by
     `RunningCommonRoom`;
   - `session_room.rs` publish failures (`broadcast_new_activity`, worktree events) →
     `livekit_publish_failed(topic)`; each hosted session room holds an `OpenRoom`.
   → `./dev cargo test -p tddy-daemon-livekit --lib connection_counters`
4. **Listeners** — wrap with `InstrumentedRpcService::new(service, metrics, listeners::…)`:
   Desktop's `MultiRpcService` (`packages/tddy-desktop/src-tauri/src/lib.rs:344`, `DESKTOP`); the common
   room's RPC participant service (`common_room_supervisor.rs:445`, `LIVEKIT_ROSTER`); the local socket
   server (`tddy-daemon/src/runtime/tasks.rs` `spawn_local_socket_server`, `LOCAL_SOCKET`); the agent tool
   sockets (`tddy-daemon-kernel/src/agent_tool_sockets.rs:483`, `AGENT_SOCKET`). Each only when the runtime
   has a registry.
5. **Registry lifetime** — `tddy_daemon::runtime::daemon_metrics_for`: `Some` when `config.metrics` is
   set **or** `config.metrics_store.enabled`. Add `DaemonMetricsSource::new(metrics)` to the sampler n7's
   `daemon_store` returns (pass it as an extra source from the daemon wiring).
6. **Store source** — `packages/tddy-metrics-store/src/sources.rs` `DaemonMetricsSource::sample`: map
   each `MetricSample` to a store `Sample` (labels into the `BTreeMap`, `SeriesKind::Counter` when
   `counter`, unit `count`). → `./dev cargo test -p tddy-metrics-store --test daemon_metrics_source`
7. **Gates** — `./test -p tddy-metrics -p tddy-rpc -p tddy-metrics-store -p tddy-daemon-livekit -p
   tddy-daemon`; clippy `--no-deps` on those five (and `tddy-desktop` for the wrap); `./dev cargo fmt`.

Do **not**: use room names as label values (unbounded cardinality), change family names already
published, or change the store schema (n7 #1139).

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

Approved by the operator 2026-12-04.

**tddy-metrics** — `packages/tddy-metrics/tests/connection_families.rs`
- `a_reconnect_cycle_counts_reconnecting_and_reconnected_once_each` — ❌
- `a_failed_and_a_successful_join_count_under_their_results` — ❌
- `publish_failures_and_set_metadata_timeouts_are_counted` — ❌
- `rpc_calls_are_counted_per_listener` — ❌
- `the_snapshot_holds_every_counter_with_its_labels` — ❌

**tddy-daemon-livekit** — `packages/tddy-daemon-livekit/src/connection_counters.rs` (unit)
- `room_events_map_to_their_reconnect_phases` — ❌
- `rooms_connected_follows_the_open_rooms` — ❌

**tddy-metrics-store** — `packages/tddy-metrics-store/tests/daemon_metrics_source.rs`
- `a_sampler_tick_records_rpc_and_livekit_counters_into_the_store` — ❌

**tddy-daemon** — `packages/tddy-daemon/tests/metrics_endpoint_acceptance.rs`
- `the_registry_exists_with_the_store_on_and_no_metrics_listener` — ❌ (the existing three stay green)

## Technical Debt & Production Readiness

- **Link revisions (6h):** n2 (livekit-upgrade) dropped — events are livekit 0.7.47's and the node needs
  only n7 (#1139); the listener wiring and LiveKit call sites are green's (named in the guide); the event
  mapping and room count are pure seams tested without LiveKit. Base n12 (#1144).
- **Shared-file note:** `livekit_peer_discovery.rs` is also edited by n4 (#1136); `session_room.rs` by n2,
  n3 and n11.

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
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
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
