# Changeset: the session list carries the starts still becoming sessions (#start-tab 3/8)

**Date**: 2026-12-20
**Status**: 🚧 In Progress — contract pushed (surface + failing tests)
**PR**: [#1275](https://github.com/uppin/tddy-coder/pull/1275)
**Type**: Feature
**Complexity**: 4 — proto contract change (messages, event arms, a new RPC), several crates (tddy-service, tddy-task, tddy-agent-launch, tddy-session-lifecycle wiring), feed ordering semantics (nudges, succeeded-start hand-over to its session row)
**Snapshot mode:** full — Rust and proto

## Initial Discovery

[2026-12-20-start-tab-list-starts-initial-discovery.md](./2026-12-20-start-tab-list-starts-initial-discovery.md)

## Prerequisites

| Item | Verdict | What this change does |
|---|---|---|
| [`2026-12-06-session-list-feed-over-the-file-length-budget.md`](../todo/2026-12-06-session-list-feed-over-the-file-length-budget.md) | ⚠ DURING | `session_list_feed.rs` is 681 lines; operator rule: no split here. Starts live in a new module `session_list_starts.rs`; the feed file gains only the start state, the `watch` flag and wiring (target: ≤ 40 added lines). |
| [`2026-12-06-drawer-list-has-no-watchdog-for-a-quiet-stream.md`](../todo/2026-12-06-drawer-list-has-no-watchdog-for-a-quiet-stream.md) | — Unrelated | not changed |
| [`2026-12-14-ci-did-not-run-start-session-args-parity.md`](../todo/2026-12-14-ci-did-not-run-start-session-args-parity.md) | — Unrelated | `StartSessionRequest` is not changed |
| `packages/tddy-session-lifecycle/docs/code-issues/complexity-daemon-rpc-handler-handle-rpc.md` | ⚠ DURING | The new RPC is dispatched there; one arm, no new branching beyond it. |
| [unbundle residual-methods tripwire](../../../packages/tddy-service/tests/unbundle_service_split.rs) | ⚠ DURING | `DismissSessionStart` must be registered in the residual list (`connection_service_ends_at_exactly_the_residual`) or that test fails. |

## Affected Packages

- **tddy-service**: `proto/session.proto`; `docs/watch-sessions.md` (at wrap); `tests/unbundle_service_split.rs`.
- **tddy-task**: `TaskRegistry::forget` (remove + drop the kept record).
- **tddy-agent-launch**: new `src/session_list_starts.rs`, new `src/session_start_dismiss.rs`; `src/session_list_feed.rs`, `src/session_list_feed_task.rs`, `src/session_list_feed_ports.rs`, `src/session_coordinate_handlers.rs`.
- **tddy-session-lifecycle**: `SessionService` impls (`service.rs`, `handler.rs`, `connection_service/svc_session_lifecycle_ports.rs`, `test_util.rs`) gain `dismiss_session_start`.
- **tddy-client-web**, **tddy-rust-typescript-tests**: regenerated `session_pb.ts`.

## Related Feature Documentation

- [PRD-2026-12-20-start-list-starts.md](../../ft/daemon/1-WIP/PRD-2026-12-20-start-list-starts.md)

## Summary

With `include_starts`, `ListSessions` and `WatchSessions` answer the caller's `start_session` tasks
on this host as `SessionStartEntry`s (state, latest log line, error, created session), hide a
succeeded start once its session is in the same listing, and re-list on start-task registry events
and (≤1/s per start) on a running start's new log line. `DismissSessionStart` forgets a finished,
unsuccessful start.

## Background

See the PRD. n1 made the start task kept, labelled and logged; this node lists it.

## Responsibility

- Proto: `SessionStartState`, `SessionStartEntry`, `SessionStartRemoved`, `ListSessionsRequest.include_starts`, `WatchSessionsRequest.include_starts`, `ListSessionsResponse.starts`, `SessionListSnapshot.starts`, `SessionListEvent.start_upsert` / `start_removed`, `DismissSessionStart{Request,Response}` and the RPC.
- `tddy_task::TaskRegistry::forget`.
- `tddy_agent_launch::session_list_starts`: `StartLister` (port), `RegistryStartLister` (production), `start_entry_of(handle, daemon_instance_id) -> SessionStartEntry`, `starts_still_becoming_sessions(starts, sessions)`, `spawn_start_nudger(feed, registry)`.
- `SessionListFeed`: start state, `watch(include_peers, include_starts)`, start diffing (own host only).
- `ListSessions` local starts; `dismiss_session_start_at_session_coordinate` and its wiring in every `SessionService` impl.

## Boundaries

- Peers' starts (n8 `peer-starts`): `include_peers` + `include_starts` lists only **this** host's starts here.
- No web change (n4).
- No change to the start task, its labels or its log format (n1 owns them) — read only.

## Placement

**Streak:** `#start-tab` — n3 of 8
**Unit:** stack `task-log` — position 2 of 7 (n1 · **n3** · n4 · n5 · n6 · n7 · n8)
**Base:** `feature/start-tab/task-log` (n1, #1268)
**Snapshot mode:** full
**Why stacked:** its tests list real start tasks by n1's labels, kept retention, log tail and result.

## Dependencies

| Node | What it delivers | How this PR consumes it | This PR does NOT |
|---|---|---|---|
| `n1` task-log | kept, labelled `start_session` tasks with a tagged log and `{"session_id"}` result (`start_task_spec`, `START_LABEL_*`, `START_END_TAG`) | `RegistryStartLister` reads labels, status, `log().tail(1)`, `result_json` | change the spec, labels, log lines or tags; add labels (ask n1's owner) |

## Draft PR contract

Proto changes + regenerated TS; `TaskRegistry::forget` (`// TODO(list-starts): implement`, returns
`Ok(())`); `session_list_starts` with its public items stubbed (`start_entry_of` returns a default
entry, listers return empty); `SessionListFeed::watch(include_peers, include_starts)` signature;
`dismiss_session_start_at_session_coordinate` answering `UNIMPLEMENTED`, wired in every impl;
residual list updated; the failing tests below.

## Green wave

**Wave:** 2 of 5
**Greenable independently:** no — its acceptance tests start real sessions and list them through n1's kept, labelled, logged task (behaviour of n1). Unit tests over `start_entry_of` use hand-built handles and are greenable once n1's contract is pushed.
**Concurrent with:** n4 `start-rows` (#1277) — it consumes only this node's surface
**Blocks:** n6 `peer-starts` (behaviour: its tests list a peer's starts through this node's listing); n4 #1277 (surface)

    n1 ⇒ n3      n1 → n5      n3 → n4 ⇒ n5 ⇒ n7 ⇒ n8      n4 ⇒ n7, n8      n5 ⇒ n8      n3 ⇒ n6      (n2: standalone)

    stack line and waves (pass 2, final): n1 1 · n3 2 · n4 2 · n5 3 · n6 peer-starts 3 · n7 modal-handoff 4 · n8 pane-handoff 5

## Scope

- [ ] Proto surface + regenerated TS
- [ ] Local starts in `ListSessions{include_starts}`
- [ ] Starts in the feed: snapshot, upsert on change, removed when their session is listed or when dismissed
- [ ] Nudges on registry events and on a running start's log (≤1/s per start)
- [ ] `DismissSessionStart` with its refusals
- [ ] Docs at wrap (`watch-sessions.md`, PRD applied)

## Technical Changes

### State A

- `session.proto:265-320` `WatchSessionsRequest{session_token, include_peers}`, `SessionListEvent{snapshot|upsert|removed|unreachable}`, `SessionListSnapshot{sessions, unreachable_hosts}`, `ListSessionsResponse{sessions, unreachable_hosts}` (:308-312).
- `session_list_feed.rs` (681): `SessionLister`/`PeerSessionLister` ports (:27-40), `SessionListFeed::new` (:127), `nudge` (:151), `watch(include_peers)` (:250); `session_list_feed_task.rs` (270): `diff_events` (:22), `list_own` (:60), `listing_task` (:181); `session_list_feed_ports.rs` (315): `OwnSessionLister`, `ProductionPeerLister`, `SessionListFeeds`, `session_list_feed_for_user` (:231).
- `session_coordinate_handlers.rs:49-64` `list_sessions_at_session_coordinate`.
- `TaskRegistry::remove` (`registry.rs:225-230`) leaves a kept task's stored record.

### State B / Delta

#### tddy-service — `session.proto`
```proto
enum SessionStartState { SESSION_START_STATE_UNSPECIFIED = 0; SESSION_START_RUNNING = 1;
  SESSION_START_SUCCEEDED = 2; SESSION_START_FAILED = 3; SESSION_START_CANCELLED = 4; }
message SessionStartEntry {
  string task_id = 1; string daemon_instance_id = 2; string project_id = 3; string session_type = 4;
  string agent = 5; string display_name = 6; string target = 7; string orchestrator_session_id = 8;
  SessionStartState state = 9; string latest_line = 10; string error = 11; string session_id = 12;
  uint64 started_unix_ms = 13; uint64 finished_unix_ms = 14; }
message SessionStartRemoved { string task_id = 1; string daemon_instance_id = 2; }
message DismissSessionStartRequest { string session_token = 1; string task_id = 2; }
message DismissSessionStartResponse {}
// ListSessionsRequest / WatchSessionsRequest: bool include_starts = <next>;
// ListSessionsResponse / SessionListSnapshot: repeated SessionStartEntry starts = <next>;
// SessionListEvent oneof: SessionStartEntry start_upsert = 5; SessionStartRemoved start_removed = 6;
// SessionService: rpc DismissSessionStart(DismissSessionStartRequest) returns (DismissSessionStartResponse);
```
#### tddy-task
- `TaskRegistry::forget(&self, id: &TaskId) -> Result<(), TaskLogError>`: `remove` plus `store.drop_task` when the registry has a store.
#### tddy-agent-launch
- `session_list_starts.rs`: `#[async_trait] pub trait StartLister: Send + Sync { async fn list_starts(&self) -> Result<Vec<SessionStartEntry>, Status>; }`; `RegistryStartLister { registry, os_user, daemon_instance_id }` (filters `kind == START_TASK_KIND` and label `os_user`); `START_TASK_KIND` re-exported here (pass 2 made the const in `start_task.rs` `pub` for that); `start_entry_of`; `starts_still_becoming_sessions`; `spawn_start_nudger(feed: &Arc<SessionListFeed>, registry: Arc<TaskRegistry>)` (registry events → `nudge`; per running start, its log's `subscribe()` → `nudge` throttled to 1/s).
- `session_list_feed.rs`: `SessionListFeed::new_with_starts(own, starts: Arc<dyn StartLister>, peers, pacing) -> Arc<Self>` (pass 2: a second constructor, since `new` returns an `Arc`; the feed holds `starts: Option<Arc<dyn StartLister>>`, `None` from `new`); own-host `starts` state; `watch(include_peers, include_starts)`; snapshot includes starts when asked; watchers without `include_starts` never see start events.
- `session_list_feed_task.rs`: `list_own` also lists starts, applies `starts_still_becoming_sessions`, diffs by `task_id` → `start_upsert` / `start_removed`.
- `session_list_feed_ports.rs`: production feed built with `new_with_starts(…, RegistryStartLister…, …)` and the nudger spawned.
- `session_coordinate_handlers.rs`: `list_sessions_at_session_coordinate` adds local starts when `include_starts`; `watch_sessions` passes the flag.
- `session_start_dismiss.rs`: `LaunchSessions::dismiss_session_start_at_session_coordinate` — resolve the caller's OS user; unknown task / not a start → `NOT_FOUND`; label `os_user` ≠ caller → `PERMISSION_DENIED`; running → `FAILED_PRECONDITION` ("the start is still running — cancel it first"); else `forget` and nudge the caller's feed.
#### tddy-session-lifecycle
- `dismiss_session_start` in every `SessionService` impl (delegating to the launch service, or `unimplemented` in `test_util.rs` as its siblings do).

## Implementation — numbered green steps

1. **Proto + TS.** Edit `session.proto`; regenerate (`./dev scripts/generated-code.sh write packages/tddy-client-web`, `… packages/tddy-rust-typescript-tests`); add `DismissSessionStart` to every `SessionService` impl and to the residual list in `packages/tddy-service/tests/unbundle_service_split.rs`.
   Prove: `./dev cargo build -p tddy-session-lifecycle -p tddy-daemon` ; `./dev cargo test -p tddy-service --test unbundle_service_split`; `./dev bun run generated-code`.
2. **`TaskRegistry::forget`.** Prove: `./dev cargo test -p tddy-task --test kept_tasks_acceptance forgetting`.
3. **Start entries.** `start_entry_of`, `RegistryStartLister`, `starts_still_becoming_sessions`.
   Prove: `./dev cargo test -p tddy-agent-launch --test session_list_starts`.
4. **Feed.** Start state, `watch(.., include_starts)`, diffing, nudger.
   Prove: `./dev cargo test -p tddy-agent-launch --test session_list_feed_acceptance` (existing and new tests).
5. **ListSessions + Dismiss.** Prove: `./dev cargo test -p tddy-session-lifecycle --test session_list_starts_acceptance`.
6. **Scoped gates.** `./dev cargo clippy -p tddy-task -p tddy-agent-launch -p tddy-session-lifecycle -p tddy-service -- -D warnings`; `./dev cargo fmt --all --check`; the four test commands above; push; CI.
7. **Docs** at wrap: `packages/tddy-service/docs/watch-sessions.md` (starts), PRD applied.

## Testing Plan

- **Feed (in-memory ports)** — extend `packages/tddy-agent-launch/tests/session_list_feed_acceptance.rs`
  with a `ThisHostsStarts` double implementing `StartLister` (as `ThisHost` does for sessions).
- **Entries** — `packages/tddy-agent-launch/tests/session_list_starts.rs` over a real `TaskRegistry`
  with tasks spawned under n1's `start_task_spec`-shaped labels and logs (bodies that append lines
  and end as told — a `TaskBody` test double holding on a `tokio::sync::Notify`, no sleeps).
- **Acceptance (real start)** — `packages/tddy-session-lifecycle/tests/session_list_starts_acceptance.rs`,
  harness of n1's `start_task_log_acceptance.rs`. `a_daemon_holding_starts_at_the_cut` holds a start
  at its worktree cut with a one-shot `post-checkout` hook that writes to one named pipe and blocks
  reading another until the test releases it — no sleeps; `a_daemon_cloning_from` a missing
  `file://` URL for a failed start; a second token maps to another OS user for the refusal.

## Acceptance Tests

### tddy-session-lifecycle — `tests/session_list_starts_acceptance.rs`
- `a_running_start_is_listed_with_its_project_agent_and_latest_line_before_its_session_exists`
- `a_start_is_not_listed_without_include_starts`
- `a_succeeded_start_leaves_the_list_once_its_session_is_listed`
- `a_failed_start_stays_listed_with_its_error_until_dismissed`
- `a_cancelled_start_stays_listed_as_cancelled_until_dismissed` — added at the 6e review: a cancelled start
  stays, as `SESSION_START_CANCELLED`, until dismissed (the PRD's rule, same as failed)
- `dismissing_a_running_start_is_refused_until_it_is_cancelled`
- `dismissing_another_users_start_is_refused`
- `dismissing_an_unknown_start_is_refused_naming_it`

### tddy-agent-launch — `tests/session_list_feed_acceptance.rs` (new tests)
- `a_watcher_asking_for_starts_gets_them_in_its_snapshot`
- `a_starts_newer_latest_line_is_pushed_as_an_upsert`
- `a_start_whose_session_is_listed_is_removed_as_its_session_is_upserted`
- `a_watcher_not_asking_for_starts_never_sees_a_start_event`

### tddy-agent-launch — `tests/session_list_starts.rs`
- `a_start_task_becomes_an_entry_with_its_labels_state_and_latest_line`
- `another_users_start_is_not_listed`
- `a_succeeded_start_carries_the_session_its_result_names`
- `a_failed_start_carries_its_error`
- `a_succeeded_start_is_hidden_once_its_session_is_in_the_same_listing`

### tddy-task — `tests/kept_tasks_acceptance.rs` (new test)
- `forgetting_a_kept_task_removes_it_and_its_stored_record`

## TODO

- [x] Record initial discovery (`2026-12-20-start-tab-list-starts-initial-discovery.md`)
- [x] Cross-check `packages/*/docs/code-issues/` and `docs/dev/todo/` for items this change touches (Step 2b)
- [x] Create/update PRD documentation
- [x] Create changeset (this document)
- [x] Create failing acceptance tests
- [x] Run acceptance tests (verify they fail)
- [x] USER REVIEW — acceptance tests (orchestrator, for the operator, 2026-12-20; added the cancelled-start red)
- [ ] TDD Red — write failing unit/integration tests
- [ ] TDD Green — implement with quality code
- [ ] Update documentation with progress
- [ ] Repeat Red→Green→Update cycle until feature complete
- [ ] Run the touched packages' tests (`./test -p {package}` per package) — verify 100% pass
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

## Technical Debt & Production Readiness

### Contract commit notes (2026-12-20)

- **Baseline:** the branch's base is n1's contract tip (#1268), whose four packages passed
  `cargo check --all-targets` at n1's 6g. A baseline build started here ran while the surface was
  being written and failed on the half-written module, so it is not evidence either way.
- **Proto field fan-out:** `include_starts` / `starts` were added to 50 struct literals of
  `ListSessionsRequest`, `ListSessionsResponse`, `SessionListSnapshot` across `tddy-agent-launch`,
  `tddy-session-lifecycle`, `tddy-session-split`, `tddy-session-sync`, `tddy-daemon` (tests),
  `tddy-daemon-rpc` and `tddy-tools-cli` (`include_starts: false` / `starts: Vec::new()` — no
  behaviour). `cargo check --all-targets` on all of those passes.
- **`SessionListFeed::watch(include_peers, include_starts)`:** 17 existing call sites pass `false`.
- **Red state (contract commit)** — 🔴 all intended, each on this node's own TODO:
  - `tddy-session-lifecycle` `session_list_starts_acceptance` — 🔴 8/8 (no start listed;
    `DismissSessionStart` answers `Unimplemented`). The running-start test's `latest_line` also
    needs n1's start log (the recorded n1 ⇒ n3 need); its listing fails first regardless.
  - `tddy-agent-launch` `session_list_starts` — 🔴 5/5 (`start_entry_of` returns a default entry,
    `RegistryStartLister` lists nothing, `starts_still_becoming_sessions` is the identity). These
    need **no** n1 behaviour: n1's TODO `append_tagged` still appends the text, and state, error
    and session id come from the task's status and result, not from tags.
  - `tddy-agent-launch` `session_list_feed_acceptance` — 🔴 3 of the 4 new (the feed ignores
    `include_starts`); `a_watcher_not_asking_for_starts_never_sees_a_start_event` passes as a guard;
    12 existing pass.
  - `tddy-task` `kept_tasks_acceptance` — 🔴 `forgetting_a_kept_task_removes_it_and_its_stored_record`
    (`forget` is a no-op); 5 existing pass.
  - `tddy-service` `unbundle_service_split` — 29/29 pass with `DismissSessionStart` registered.
- ⚠️ Pre-existing, not this node's: `cargo clippy … -- -D warnings` stops in `tddy-session-activity`
  (`src/session_deletion.rs:10`, unused import), on master too.

## Decisions & Trade-offs

- **A separate `SessionStartEntry`**, not a `SessionEntry` with a start field: a start cannot be
  attached, resumed or deleted, and every `SessionEntry` consumer (tools, catalogs, the CLI) would
  otherwise have to learn to skip it. `include_starts` keeps them unchanged.
- **Every streamed start the user owns is listed** (operator, 2026-12-20) — web, orchestrator and
  spawned-conversation starts alike.
- **Dismiss forgets the kept task for every viewer** (operator: "Until dismissed").
- **Starts are keyed by `(daemon_instance_id, task_id)`**; a succeeded start is hidden once its
  session is in the same listing, so a watcher sees `start_removed` and the session's `upsert`
  in one diff.

## Refactoring Needed

_(populated by validation phases)_

## Validation Results

_(populated by validation commands)_
