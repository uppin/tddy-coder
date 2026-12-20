# The session list carries the starts still becoming sessions - PRD

**Date**: 2026-12-20
**PRD Type**: Enhancement
**Streak**: `#start-tab` — n3 of 8 (branch `feature/start-tab/list-starts`)

## Affected Features

- **Primary**: `packages/tddy-service/docs/watch-sessions.md` and
  [project-concept.md](../project-concept.md) — `ListSessions` / `WatchSessions` answer starts beside
  sessions.
- **Related**: [background-tasks.md](../background-tasks.md) § Session starts run as tasks — a
  finished start is dismissed by its owner.

## Summary

`ListSessions` and `WatchSessions`, when asked with `include_starts`, also answer the caller's
session starts on this host that have not become a listed session: each start's task, owner,
project, agent, target, state (running, failed, cancelled, or succeeded-but-not-yet-listed), its
latest progress line, its error, and — once it succeeded — the session it created. A watcher sees
a start appear, its latest line change, and the start leave once its session is listed. A finished
start that failed or was cancelled stays until its owner dismisses it with the new
`DismissSessionStart`, which deletes the kept task.

## Background

A session becomes listable only when its `.session.yaml` is written — after the agent launched — and
its id is minted after the clone. So a start is absent from every list for its whole duration (4.5
minutes on a Coder target). n1 made each streamed start a kept task with labels and a log; this node
lists those tasks. Callers that do not ask for starts (tools, catalogs, the CLI) see no change.

## Proposed Changes

### What's Changing

1. `session.proto`:
   - `SessionStartEntry { task_id, daemon_instance_id, project_id, session_type, agent,
     display_name, target, orchestrator_session_id, state (SessionStartState: RUNNING, SUCCEEDED,
     FAILED, CANCELLED), latest_line, error, session_id, started_unix_ms, finished_unix_ms }`.
   - `ListSessionsRequest.include_starts`, `WatchSessionsRequest.include_starts`.
   - `ListSessionsResponse.starts`, `SessionListSnapshot.starts`.
   - `SessionListEvent.start_upsert` (`SessionStartEntry`) and `start_removed`
     (`SessionStartRemoved { task_id, daemon_instance_id }`).
   - `rpc DismissSessionStart(DismissSessionStartRequest { session_token, task_id }) returns
     (DismissSessionStartResponse)`.
2. Which starts are listed: the `start_session` tasks of this host's registry whose `os_user` label
   is the caller's OS user, minus a succeeded start whose session this same listing already holds.
3. The feed (one per OS user) re-lists when a start task is spawned or finishes, and when a running
   start writes a log line — at most once a second per start — so the latest line stays current.
4. `DismissSessionStart` removes a failed or cancelled start (its kept task and stored log) and the
   feed emits `start_removed`. It refuses a running start (`FAILED_PRECONDITION`, "cancel it
   first"), a start owned by another OS user (`PERMISSION_DENIED`), and an unknown one
   (`NOT_FOUND`).

### What's Staying the Same

- `SessionEntry`, the session rows, and every caller that does not pass `include_starts`.
- Peers' starts: `include_peers` still lists peers' **sessions** only (peers' starts are n8).

## Impact Analysis

### Technical Impact

- `tddy-service` (proto), `tddy-agent-launch` (`session_list_feed*`, a new `session_list_starts`
  module, `list_sessions_at_session_coordinate`, the dismiss handler), the service trait wiring
  through `tddy-session-lifecycle`'s `DaemonSessionHost` (and any other `SessionService` impl —
  `unbundle_service_split`'s residual-methods list must register the new RPC).
- `session_list_feed.rs` is over its budget (TODO
  `docs/dev/todo/2026-12-06-session-list-feed-over-the-file-length-budget.md`; operator rule: no
  split here) — start listing lives in a new module; the feed file gains only wiring.

### User Impact

None until the web reads it (n4). Tools see no change.

## Implementation Plan

See `docs/dev/1-WIP/2026-12-20-start-tab-list-starts.md`.

## Acceptance Criteria

- [ ] With `include_starts`, `ListSessions` answers a running start of the caller, with its
  project, agent, state `RUNNING` and latest line, before its session exists.
- [ ] A `WatchSessions` watcher with `include_starts` gets the start in its snapshot or as
  `start_upsert`, sees its latest line change, and gets `start_removed` once the session is listed
  (and that session's `upsert`).
- [ ] A failed start stays listed `FAILED` with its error until dismissed; `DismissSessionStart`
  removes it (and its stored task), and the watcher gets `start_removed`.
- [ ] Dismissing a running start, another user's start, or an unknown one is refused with the codes
  above.
- [ ] Without `include_starts`, nothing changes.

## References

- Streak `#start-tab`: depends on n1 (task-log); read by n4 (start-rows), extended to peers by n8.
