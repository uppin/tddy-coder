# Changeset: a session keeps a hosts roster — its own and its children's hosts plus manual ones — with live state and free disk

**Date**: 2026-12-04
**Status**: 🚧 In Progress
**Type**: Feature
**Complexity**: 5 — a new crate, a new proto service, adapters over the session catalog and the work queue, a poller with ordering/cadence semantics, remote I/O (df over a remote shell)
**Streak**: `#host-roster` 4/10 — `feature/host-roster/host-roster`
**PR**: [#1123](https://github.com/uppin/tddy-coder/pull/1123) (draft)

## Initial Discovery

[2026-12-04-host-roster-host-roster-initial-discovery.md](./2026-12-04-host-roster-host-roster-initial-discovery.md)
— Exploration 3 (work queue, worktree disk, session record) and Exploration 2 (host ids) are the State A sources.

## Prerequisites

| Entry | Verdict |
|---|---|
| [2026-11-30-coder-exec-that-never-connects-reports-a-timeout.md](../todo/2026-11-30-coder-exec-that-never-connects-reports-a-timeout.md) | **During.** The remote `df` probe doubles as reachability; it runs under its own short deadline (15 s) so a hang reads unreachable "did not answer within 15 s", not a transfer timeout. The entry's general fix (a connect deadline inside `CoderShell::exec`) is not claimed. |
| [2026-11-16-coder-hosts-never-run-against-a-real-deployment.md](../todo/2026-11-16-coder-hosts-never-run-against-a-real-deployment.md) | **Reference** (status words come through n3). |

## Affected Packages

- **tddy-host-roster** (new): record, store, auto derivation, live view, poller, and `RosterPort` — its implementation of host-service's `HostRosterPort`
- **tddy-service**: `host.proto` gains `ListHostRoster`, `WatchHostRoster`, `AddRosterHost`, `RemoveRosterHost`, `GetHostDisk` and their messages
- **tddy-host-service**: the `HostRosterPort` trait (proto-shaped), the five handlers (roster ones routed to the session's daemon, `GetHostDisk` peer-routed, local `df`), `with_host_roster`
- **tddy-client-web** / **tddy-rust-typescript-tests**: regenerated `host_pb.ts`
- **tddy-daemon**: wiring — `HostDirectory` over `HostServiceImpl`'s known and derived hosts, the `ShellForHost` for remote `df`, `with_host_roster`, the poller task
- **tddy-daemon**: wiring (service mount, poller task)

## Related Feature Documentation

- PRD: [docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-host-roster.md](../../ft/daemon/1-WIP/PRD-2026-12-04-host-roster-host-roster.md)
- [docs/ft/daemon/project-concept.md](../../ft/daemon/project-concept.md), [docs/ft/coder/pr-stacking.md](../../ft/coder/pr-stacking.md)

## Summary

Each session gets a hosts roster: automatic entries (own host, spawned children, queue-item sessions)
computed live, manual entries and removed ids persisted in `host-roster.yaml` in the session dir. A
poller builds a live view per entry — reachability, n3's lifecycle state, the running lifecycle task
(n1 registry by `host` label), free disk — and `HostService` lists, watches, adds and removes through
a `HostRosterPort` the roster crate implements.

## Responsibility

- crate `tddy-host-roster`: `RosterHostKind`, `RosterOrigin`, `RosterEntry`, `RosterRecord`,
  `HostRosterStore`, `AutoHost`, traits `RosterSessionSource`, `HostDirectory`, `DiskProbe`,
  `HostDisk`, `Reachability`, `RunningTaskRef`, `RosterHostView`, `HostRoster`, `RosterUpdate`,
  `RosterPoller`, `RemoteShellDiskProbe`, `RosterError`, constants `ROSTER_FILE`,
  `POLL_INTERVAL` (30 s), `ACTIVE_TASK_POLL_INTERVAL` (5 s), `DISK_PROBE_INTERVAL` (5 min),
  `PROBE_DEADLINE` (15 s); `RosterPort` (implements `HostRosterPort`), `ShellForHost`, `DaemonDiskSource`;
  `SessionDirRosterSource` — the `RosterSessionSource` over the sessions dir: the session's own
  `.session.yaml` (agent / codebase daemon, target), every session whose `changeset.yaml` names it as
  `orchestrator_session_id`, and its `work-queue.yaml` items (`session_id`, `linked_sessions`) — through
  `tddy-core`'s re-exported `tddy-changeset` readers; no catalog query exists for children today.
- `tddy_host_service::host_roster_port` — trait `HostRosterPort` (`list`, `watch`, `add`, `remove` in proto
  types) + `NoHostRoster`; `HostServiceImpl::with_host_roster`; handlers for the four roster RPCs and `GetHostDisk`.
- `host.proto`: the five RPCs + `RosterHost`, `HostDisk`, `RunningTaskRef`, `RosterHostKindProto`, events.
- The adapters and wiring listed under Affected Packages.

## Boundaries

- No tools (n9 `host-tools`), no activities (n8 `host-activities` hooks into this node's poller and
  add), no UI (n10).
- Does not remove `worktree_disk` from `work_queue_status` (n9) or the work item row (n10).
- Does not start/stop/reschedule hosts — it only reads n3's state.
- Does not change the Hosts screen, known-hosts registry or derived-host listings.

## Placement

**Streak:** `#host-roster` — n4 of 10
**Unit:** stack `task-log` — position 4 of 10 (n1 · n2 · n3 · **n4** · … · n10)
**Base:** `feature/host-roster/coder-lifecycle` (n3)
**Why stacked:** reads lifecycle state through n3's `HostLifecycleResolver` types, and the running
task through n1's labelled registry.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` task-log (#1120) | `TaskRegistry::list_matching(TaskFilter{host, states})`, `LABEL_HOST`, `HOST_*` kinds via n3 | finds the running lifecycle task of each host | change task types or retention |
| `n3` coder-lifecycle (#1122) | `HostLifecycleResolver`, `HostLifecycleState`, `HostPower`, `host_kind_of`, proto `HostLifecycleState` | each live entry carries `resolve(..).state()`; the proto `RosterHost.lifecycle` reuses n3's message | implement a provider, change the port, or call start/stop |

## Draft PR contract

First push: the crate with the types, traits and method signatures above (bodies
`// TODO(host-roster): implement`), the five `host.proto` RPCs with `unimplemented`
handlers, adapter structs with `todo` bodies, and the failing tests below.

## Green wave

**Wave:** 2 of 3
**Greenable independently:** after n1 is green — the running-task test uses a real `TaskRegistry`
with a labelled task (behaviour need on n1). n3 is consumed through an injected fake
`HostLifecycleResolver` (surface only).
**Concurrent with:** n3, n5, n6
**Blocks:** n8, n9 (behaviour: the real roster store and poller); n5, n10 (surface)

    n1 ⇒ n3, n4, n5, n6, n8, n9      n1 → n2
    n3 ⇒ n7                          n3 → n4, n6, n8, n9, n10
    n4 ⇒ n8, n9                      n4 → n5, n10
    n5 ⇒ n9      n7 → n9, n10      n2 → n10

## Scope

- [x] Record + store (`host-roster.yaml`, single writer, unknown keys kept)
- [x] Auto derivation: own host, `orchestrator_session_id` children, queue-item sessions (agent host, codebase host, SSH/Coder target)
- [x] Manual add (validated through `HostDirectory`) and remove (any entry; removed auto entries never return automatically)
- [x] Live view + poller cadences + disk probes (local df / remote `df -Pk ~` / `GetHostDisk` for another daemon)
- [x] Roster RPCs on `HostService` through `HostRosterPort` (+ owner check) and `GetHostDisk`
- [x] Adapters + wiring

## Technical Changes

### State A

No per-session host list. Session host facts in `.session.yaml` (`target`, `daemon_instance_id`,
`codebase_daemon_instance_id`, `orchestrator_session_id` — `tddy-changeset`); work items carry
`session_id` + `linked_sessions[].daemon_instance_id` (`work-queue.yaml`). List state precedent:
`tabs.yaml` (`tddy-changeset/src/tab_roster.rs`, store in `tddy-cli-sessions/src/tab_roster_store.rs`).
Disk: `tddy-worktree-service/src/filesystem_space.rs` (`df -Pk`, `LOW_FREE_SPACE_BYTES` = 25 GiB).

### State B

```rust
// tddy_host_roster
pub const ROSTER_FILE: &str = "host-roster.yaml";
pub enum RosterHostKind { Daemon, Ssh, Coder, Vm }
pub enum RosterOrigin { Auto { via_sessions: Vec<String> }, Manual { added_unix_ms: u64 } }
pub struct RosterEntry { pub host_id: String, pub label: String, pub kind: RosterHostKind, pub origin: RosterOrigin }
pub struct RosterRecord { pub manual: Vec<ManualHost>, pub removed: Vec<String> }   // serde, unknown keys kept
pub struct ManualHost { pub host_id: String, pub label: String, pub added_unix_ms: u64 }
pub struct HostRosterStore { /* tddy-fs; one writer per session dir */ }
pub struct AutoHost { pub host_id: String, pub label: String, pub kind: RosterHostKind, pub via_session: String }
#[async_trait] pub trait RosterSessionSource: Send + Sync { async fn auto_hosts(&self, session_id: &str) -> Result<Vec<AutoHost>, RosterError>; }
pub struct HostDescription { pub label: String, pub kind: RosterHostKind }
#[async_trait] pub trait HostDirectory: Send + Sync { async fn describe(&self, subject: &str, host_id: &str) -> Result<HostDescription, RosterError>; }
pub struct HostDisk { pub free_bytes: u64, pub total_bytes: u64, pub low: bool, pub observed_unix_ms: u64 }
#[async_trait] pub trait DiskProbe: Send + Sync { async fn free_disk(&self, subject: &str, host_id: &str, kind: RosterHostKind) -> Result<HostDisk, String>; }
pub enum Reachability { Reachable, Unreachable(String), Unknown }
pub struct RunningTaskRef { pub task_id: String, pub daemon_instance_id: String, pub kind: String }
pub struct RosterHostView { pub entry: RosterEntry, pub reachability: Reachability,
    pub lifecycle: Option<HostLifecycleState>, pub running_task: Option<RunningTaskRef>, pub disk: Option<HostDisk> }
pub enum RosterError { UnknownHost(String), NotOwner, Store(String), Source(String) }
pub struct HostRoster { /* store root, sources, resolver, tasks, disk probe, clock, view cache, broadcast */ }
impl HostRoster {
    pub async fn entries(&self, session_id: &str) -> Result<Vec<RosterEntry>, RosterError>;
    pub async fn view(&self, session_id: &str) -> Result<Vec<RosterHostView>, RosterError>;
    pub async fn add(&self, subject: &str, session_id: &str, host_id: &str) -> Result<RosterEntry, RosterError>;
    pub async fn remove(&self, session_id: &str, host_id: &str) -> Result<bool, RosterError>;
    pub fn subscribe(&self, session_id: &str) -> broadcast::Receiver<RosterUpdate>;
    pub async fn refresh_now(&self, session_id: &str);
}
pub struct RosterUpdate { pub session_id: String, pub previous: Vec<RosterHostView>, pub current: Vec<RosterHostView>, pub manual_add: Option<String> }
pub struct RosterPoller { /* tick(now): 30 s per watched host, 5 s while a lifecycle task runs, disk ≤ 5 min */ }
pub struct RemoteShellDiskProbe { /* a shell resolver port + local df + GetHostDisk client for other daemons */ }
```

`RosterUpdate` carries both views so n8 can diff them without re-deriving. Removal: a manual entry is
deleted; an auto entry's id goes to `removed`, and `entries` filters `removed` for auto origins only —
a manual `add` of a removed id deletes it from `removed`. The same host from several sessions is one
entry whose `via_sessions` lists them. Unreachable: a daemon host offline on the common room
(reason "offline"), a derived host whose state read or disk probe failed (the error's words).

```proto
// host.proto — HostService gains:
rpc ListHostRoster (ListHostRosterRequest) returns (ListHostRosterResponse);
rpc WatchHostRoster (WatchHostRosterRequest) returns (stream HostRosterEvent);
rpc AddRosterHost (AddRosterHostRequest) returns (AddRosterHostResponse);
rpc RemoveRosterHost (RemoveRosterHostRequest) returns (RemoveRosterHostResponse);
rpc GetHostDisk (GetHostDiskRequest) returns (GetHostDiskResponse);
enum RosterHostKindProto { ROSTER_HOST_KIND_UNSPECIFIED = 0; ROSTER_HOST_KIND_DAEMON = 1; ROSTER_HOST_KIND_SSH = 2; ROSTER_HOST_KIND_CODER = 3; ROSTER_HOST_KIND_VM = 4; }
message HostDisk { uint64 free_bytes = 1; uint64 total_bytes = 2; bool low = 3; uint64 observed_unix_ms = 4; }
message RunningTaskRef { string task_id = 1; string daemon_instance_id = 2; string kind = 3; }
message RosterHost { string host_id = 1; string label = 2; RosterHostKindProto kind = 3; bool manual = 4;
  repeated string via_session_ids = 5; uint64 added_unix_ms = 6; bool reachable = 7; string unreachable_reason = 8;
  HostLifecycleState lifecycle = 9; RunningTaskRef running_task = 10; HostDisk disk = 11; }
// `daemon_instance_id` names the daemon holding the session (empty: this one); the call is routed there.
message ListHostRosterRequest { string session_token = 1; string session_id = 2; string daemon_instance_id = 3; }
message ListHostRosterResponse { repeated RosterHost hosts = 1; }
message WatchHostRosterRequest { string session_token = 1; string session_id = 2; string daemon_instance_id = 3; }
message HostRosterEvent { repeated RosterHost hosts = 1; }   // the whole roster each time; the first is the snapshot
message AddRosterHostRequest { string session_token = 1; string session_id = 2; string host_id = 3; string daemon_instance_id = 4; }
message AddRosterHostResponse { RosterHost host = 1; }
message RemoveRosterHostRequest { string session_token = 1; string session_id = 2; string host_id = 3; string daemon_instance_id = 4; }
message RemoveRosterHostResponse { bool removed = 1; }
message GetHostDiskRequest { string session_token = 1; string daemon_instance_id = 2; }
message GetHostDiskResponse { HostDisk disk = 1; }
```

### Delta

- **tddy-host-roster** (new crate; deps: tddy-host-service, tddy-task, tddy-fs, tddy-remote-shell,
  tddy-service, tddy-rpc, tddy-core, tddy-worktree-service (`filesystem_space`); workspace crates `async-trait`, `serde`, `serde_yaml`, `tokio`; no new external crate).
- **tddy-service**: `host.proto` (five RPCs and their messages).
- **workspace**: `Cargo.toml` member `packages/tddy-host-roster`; the crate's `README.md` / `AGENTS.md`.
- **tddy-host-service**: `host_roster_port.rs`, `service/host_roster.rs`, `service/host_disk.rs`, the builder.
- **tddy-daemon**: `with_host_roster(RosterPort)` on the `HostServiceImpl` it mounts; the `HostDirectory`
  adapter over that service's known/derived hosts; `ShellForHost` over `shell_for_session_target`; spawn the poller.

## Implementation Milestones

- [x] Record + store
- [x] Auto derivation + manual add/remove semantics
- [x] Live view: lifecycle + running task + reachability
- [x] Disk probes + cadences
- [x] Service + `GetHostDisk`
- [x] Adapters + wiring

## Testing Plan

`tddy-host-roster` integration tests with tempdir session dirs, fake `RosterSessionSource` /
`HostDirectory` / `DiskProbe` / `HostLifecycleResolver`, a real `TaskRegistry`, and a manual clock
for the poller (no sleeps). `RemoteShellDiskProbe` tested over `tddy-remote-shell`'s `InMemoryShell`
(test-support feature). `SessionDirRosterSource` is tested over a real sessions dir (tempdir).

## Acceptance Tests

**tddy-host-roster** — `packages/tddy-host-roster/tests/roster_entries_acceptance.rs`
- `a_roster_lists_its_own_host_and_each_child_and_queue_item_host_once_with_the_sessions_it_came_from`
- `a_caller_whose_sessions_do_not_hold_the_session_is_refused` (the owner check: the session dir must be
  under the caller's OS user's sessions base)
- `a_manually_added_host_is_listed_as_manual_and_survives_a_new_roster_over_the_same_session_dir`
- `a_removed_automatic_entry_stays_hidden_when_another_child_lands_on_that_host`
- `adding_a_removed_automatic_host_manually_brings_it_back`
- `adding_an_unknown_host_id_is_refused_naming_it`

**tddy-host-roster** — `packages/tddy-host-roster/tests/roster_live_view_acceptance.rs`
- `an_entry_carries_its_hosts_lifecycle_state_and_scheduled_shutdown`
- `an_entry_carries_the_running_lifecycle_task_of_its_host`
- `a_running_coder_host_shows_its_free_disk_measured_through_the_disk_probe` (the remote `df` itself is
  `RemoteShellDiskProbe`'s, exercised in green over `InMemoryShell`)
- `a_failed_disk_probe_marks_the_host_unreachable_with_the_reason`
- `a_stopped_host_keeps_its_last_disk_value_and_its_age`
- `the_poller_cadence_is_thirty_seconds_and_five_while_a_lifecycle_task_runs` (`HostRoster::refresh_due`
  under a manual clock)
- `a_roster_update_carries_the_previous_and_current_views`

**tddy-host-service** — `packages/tddy-host-service/tests/host_roster_rpc_acceptance.rs`
- `list_host_roster_asks_the_port_with_the_callers_subject_and_os_user`
- `watch_host_roster_sends_the_snapshot_then_each_change`
- `an_unknown_token_cannot_read_a_roster`
- `get_host_disk_answers_this_daemons_free_and_total_disk`

**tddy-host-roster** — `packages/tddy-host-roster/tests/session_dir_roster_source_acceptance.rs` (a tempdir
sessions base written with `tddy-changeset`'s own writers)
- `the_session_contributes_its_own_host`
- `a_coder_target_child_session_contributes_its_coder_workspace_host`
- `a_split_child_contributes_both_its_agent_host_and_its_codebase_host`
- `a_queue_item_linked_to_a_session_on_another_daemon_contributes_that_daemon`

## Technical Debt & Production Readiness

- `packages/tddy-rust-typescript-tests/gen/host_pb.ts` (generated, 2,496 lines) is over the
  500-line budget like every generated proto binding in the repo; it is owned by the
  generated-code drift gate, not split by hand.
- The peer `GetHostDisk` forward carries no session token (the common-room forward attests
  the caller daemon, not the person), so a peer that requires a token refuses; the refusal
  is the roster's honest unreachable reason for that daemon's disk.

**Red-step baseline (2026-12-04):** `./dev cargo clippy -p tddy-host-roster -p tddy-host-service --all-targets --no-deps -- -D warnings`
clean. Red: 17 `tddy-host-roster` tests (`roster.rs` / `session_source.rs` TODOs; the running-task test reaches
n1's `spawn_with` TODO first — the planned behaviour need) and 4 host-service RPC tests (handlers `unimplemented`).

## Decisions & Trade-offs

- **Auto entries read the sessions dir** (revised before the cut): no children query exists; the
  readers are `tddy-changeset`'s, reachable through `tddy-core`, so the adapter lives in the roster crate
  and is tested there rather than in `tddy-session-lifecycle`.
- **On `HostService`, behind a port** (revised before the cut, 2026-12-04): the roster crate depends on
  `tddy-host-service` (lifecycle types), so `HostServiceImpl` holds a `HostRosterPort` defined in
  host-service and implemented by `tddy-host-roster` — no cycle, and no new proto file to register in
  the build, descriptors, tonic adapters and three transports. The first draft's own `HostRosterService`
  was dropped for that cost.
- **Whole roster per watch event**: rosters are a handful of rows; no diff protocol.
- **Removed auto entries never return automatically** (operator, 2026-12-04).
- **Host free disk only** (operator): per-worktree sizes are not carried.

## Refactoring Needed

### From /validate-changes
### From /validate-tests
### From /validate-prod-ready
### From /analyze-clean-code

## Validation Results

### /validate-changes

✅ No gaps (2026-12-05). Stack gate: base restacked to `master`; `origin/master..HEAD`
holds only this PR's commits. Every `## Responsibility` item is implemented and covered by
the 21 acceptance tests; `## Boundaries` held (no tools, activities or UI; no start/stop —
the roster only reads lifecycle state; `worktree_disk` untouched); nothing under
`## Dependencies` was implemented here (n1's registry and n3's resolver are consumed, not
changed). New functions over the 60-line budget and the 539-line `roster.rs` were split
before wrap; scoped clippy with `-D warnings` is clean for `tddy-host-roster`,
`tddy-host-service` and `tddy-daemon`.

### /validate-tests

✅ The acceptance suites are the planned ones, unchanged since the red step: 6 + 7 + 4 in
`tddy-host-roster`, 4 in `tddy-host-service`, all passing with fake ports, a manual clock
and a real `TaskRegistry` (no sleeps).

### /validate-prod-ready

✅ No stubs, `todo!()`, mocks or test-only branches in production code; an unwired
capability returns its real error (no Coder vaults → the vault refusal; no shell for a
daemon host id; no common room → the connection refusal). The poller task is spawned once
at daemon mount.

### /analyze-clean-code

Pre-existing records in the touched packages name symbols this change did not touch
(`unlock_and_add`; `operator_workspace_roots`) and are unchanged. The
`build_session_host` record's file was touched by the wiring call in `open_served`; the
function itself is unchanged and its record gains a measurement row saying so.

## TODO

- [x] Record initial discovery (`2026-12-04-host-roster-host-roster-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests
- [x] TDD Red — write failing unit/integration tests
- [x] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [x] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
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
- [ ] Linting and formatting (`cargo clippy -p {package} -- -D warnings`, `cargo fmt`)
- [ ] USER REVIEW — scope developed, every gap approved: ready to wrap
