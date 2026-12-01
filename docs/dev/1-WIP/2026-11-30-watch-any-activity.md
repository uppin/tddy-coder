# Changeset: watches and waits follow any session activity

**Date:** 2026-11-30
**Status:** Planned (contract + failing tests)
**Type:** Feature
**Packages:** `tddy-session-activity`, `tddy-daemon-kernel`, `tddy-daemon-rpc`, `tddy-tool-engine`, `tddy-agent-launch`
**Feature:** [docs/ft/daemon/project-concept.md#watching-sessions](../../ft/daemon/project-concept.md#watching-sessions)

## Problem (State A)

- A watch matches only `question`, `permission`, `turn_finished`, `waiting_for_input`,
  `agent_notification`, `ended`, `message`, `trunk_commit` and `work_queue`. The session's activity
  stream (`agent-activity.jsonl`: every tool call with its input and result) is not a kind.
  `SessionNotificationSource::AgentToolCall` records exist, but `WatchKind::of` maps them to `None`, and
  they carry only the tool name in `text`.
- Following a Cursor agent's work therefore means polling `ReadSessionActivity` or reading its screen.
- Turn events of sessions on `mantas-udoo-ros` never reached the orchestrator's waits on 2026-11-30,
  although udoo's own log recorded them. Cross-host waits also failed with "holds none of these
  watches" while udoo was slow.

## Investigation: why udoo's turn events did not arrive

Two causes, both already fixed on `master`, in the daemon that **sends** (udoo) and the one that
**receives**:

1. **Version skew.** Cross-host relay of log records (`notification_relay.rs`) landed in #1036
   (2026-11-25 11:20). Udoo's installed `tddy-daemon` was built before it (#1073 records its binary
   as dated 2026-11-25 07:34). A pre-#1036 daemon relays nothing: its records stay in its own log.
2. **Per-run host ids.** Up to #1073 (2026-11-29), a session's changeset named its orchestrator's host
   by the daemon's per-run routing id. After the orchestrator's daemon restarted, the relay's
   `orchestrator_elsewhere` addressed a dead id. The forward was refused as an unknown daemon and
   retried forever, **without any report**.

**Minimum daemon version:** both hosts must run a build that includes #1073 (commit `a018b4513`,
which already contains #1036). Changesets written before #1073 keep a dead id, and their sessions
still relay to nobody. That loss is accepted in
[2026-11-29-cross-host-watch-follow-names-a-per-run-routing-id.md](../todo/2026-11-29-cross-host-watch-follow-names-a-per-run-routing-id.md).

What this changeset adds so the loss is no longer silent:

- When a relay destination is not on the roster for longer than a settle period, the relay reports
  it to the **local** watches that follow that host's sessions as a `host_unreachable` record
  (`relay_lost`-style: counted, never an event). This reuses #1089's
  `disconnected` pattern, applied to the watch instead of the split session.
- A peer that answers the relay call with an unknown internal tool name is reported once as
  `host_cannot_relay` with its advertised version. The receiver learns that a sender is pre-#1036
  through the follow registration (`FOLLOW_SESSION_NOTIFICATIONS`), which such a host refuses.
- "Holds none of these watches" while a host is slow is #1091's ground (wait takeover and
  visibility). This changeset does not touch it beyond reporting the unreachable host.

## Wanted (State B)

1. **`activity` watch kind.** `WatchKind::Activity` matches one record per tool call, published
   when the call **ends** (`completed` / `error`) — one event per call, never a `started` event
   (the operator decided: a wait sees each call once, with what it did and what came of it). The
   record carries an `ActivityItemNotice` with `call_id`, `tool_name`, `status`, `input`,
   `output`, `truncated` and `changed_paths`.
2. **Filters.** `ActivityFilter { tool_names, statuses, text (regex, per line, over input and output),
   paths (prefixes of changed paths) }`. Statuses are `completed` and `error` — there is no
   `running`, because a call that has not ended publishes nothing. Every field narrows the match,
   and an empty filter matches everything. It is set when the watch is created
   (`CreateSessionWatch.activity`), and a single wait can narrow it further
   (`WaitSessionWatchEvents.activity`, intersected with the watch's). A `text` that does not
   compile refuses the call.
3. **Cross-host.** Activity records travel the existing relay (`destinations_of`), the same as every
   other kind. The record JSON gains an optional `activity` field, and older receivers drop unknown
   fields because `RecordDto` is not `deny_unknown_fields`. The follow registration
   (`FollowRequest`) gains `wants_activity`, so the host holding the session publishes its calls'
   ends only while a remote watch asks; `deny_unknown_fields` is dropped from `FollowRequest`
   alone, so a follower built before the field still registers its follow. Unreachable hosts and
   hosts that cannot relay are reported as described above.
4. **Volume.**
   - `input`/`output` are cut to `ACTIVITY_TEXT_MAX_BYTES` (4 KiB) on a char boundary, with `truncated`
     set. The whole call stays readable through `ReadSessionTranscript` by its `call_id`.
   - Activity records are written to the log only while **some** watch (local, or a remote follow
     interest) asks for `activity` on that session. This keeps idle sessions from evicting the
     window. (Decided: on demand.)
   - Waits batch with the existing `max_events` and `settle_ms`. The wait holds up to
     `settle_ms` after its first event to gather more.
   - Evictions are counted in the existing `lost`.
5. **Guidance.** The orchestrator role prompt (`project_home_prompt.md`) names `activity` and its four
   filters, with the example: wait on `text: "^REPORT:"` for a child that cannot message.

## Operator decisions (2026-12-01)

1. **The `regex` crate may be added** — it is already in the tree through tddy-session-store and
   tddy-discovery; `ActivityFilter::text` is a real regular expression.
2. **Activity records are written only on demand**, while some watch or follow asks for them.
3. **One event per tool call**, emitted when the call ends (`completed` or `error`), carrying
   input, output, `truncated` and `changed_paths`. No `started` event: the start-event tests and
   the `running` status are removed from the contract.

## Stacking

**Not stacked.** Base: `master`.

- #1089 (on #1085) adds a source and a watch kind in the same five files. The overlap is one enum
  arm per file, a mechanical conflict. Stacking would make this change wait on two unrelated
  planned PRs.
- #1091 adds no kind, so there is no overlap.
- Whichever lands second rebases.

## Prerequisites (deferred-work cross-check)

| Item | Verdict |
|---|---|
| [2026-11-29-cross-host-watch-follow-names-a-per-run-routing-id.md](../todo/2026-11-29-cross-host-watch-follow-names-a-per-run-routing-id.md) | ⚠ during. An activity follow inherits it. The unreachable report makes it visible. |
| [2026-10-24-session-room-activity-broadcast-over-8k-dropped.md](../todo/2026-10-24-session-room-activity-broadcast-over-8k-dropped.md) | ℹ answered for watches. The 4 KiB cut keeps a relayed record well under the limit. |
| [2026-11-16-session-watches-are-not-shown-on-the-web.md](../todo/2026-11-16-session-watches-are-not-shown-on-the-web.md) | Unrelated. |
| `packages/tddy-session-activity/docs/code-issues/*` (3 complexity records) | Unrelated: none are in `session_watches/`. |

## Scope

- [x] Create/update PRD documentation (this changeset. The feature doc's watch-kind table gains `activity` at wrap.)
- [x] Create changeset
- [x] Contract: `session_watches::activity` (`ActivityItemNotice`, `ActivityFilter`, `ActivityStatus`, `ACTIVITY_TEXT_MAX_BYTES`), `WatchKind::Activity`
- [x] Failing tests (below)
- [x] `ActivityItemNotice::of_record` (shell command vs JSON input, result/error text, char-safe cut; `None` for a call that has not ended). The notice types live beside `AgentActivityRecord` in `tddy-changeset::agent_activity` — the session-notification kernel carries one, and the kernel sits below this crate — and are re-exported under the contract's path.
- [x] `ActivityFilter::{validated, matches}`. Needs the `regex` crate — **the developer approved it** (decision 1)
- [x] `SessionNotification.activity` / `ProjectNotificationRecord.activity` + DTO; `WatchKind::of` maps `AgentToolCall` → `Activity`
- [x] Publish an activity record from the activity-row append only while a watch or follow asks for it. The askers are the daemon's watch store and its relay's follow interests, combined behind a `WantsSessionActivity` port the activity service is built with; the hook path publishes at `PostToolUse`, and so does the transcript path — for the calls no hook reported, which are that branch's alone, so one call is still one event.
- [x] Watch tools: `activity` filter on create, narrowing on wait, `settle_ms` (already in place from #1091's groundwork)
- [x] Relay: `host_unreachable` / `host_cannot_relay` reports — a record no reader lists and no watch delivers, counted in every watch's `lost`, exactly like a relay gap; unreachable is waited out (`HOST_UNREACHABLE_SETTLE`, 30 s, injectable), cannot-relay is told once per episode with what the host answered. Detection of cannot-relay is the peer answering `unknown tool`; no daemon advertises a version over the peer path, so the answer is quoted instead of a version number.
- [x] Role prompt guidance
- [x] Acceptance: a cross-host activity watch over two in-memory hosts (`notification_relay_unit` harness): a remote `REPORT:` line arrives, and an unreachable host is reported; plus the on-demand publish and the filter, end to end over the daemon's own hook path and watch tools (`packages/tddy-daemon-rpc/tests/activity_watch_acceptance.rs`)

## Failing tests

- `packages/tddy-session-activity/tests/activity_watch_unit.rs`: 17 tests, 16 red + 1 guard (kind, notice, truncation, filter)
- `packages/tddy-agent-launch/tests/project_home_prompt_activity_guidance.rs`: 3 tests (role prompt)

## Deferred

- A remote watch over a session whose host relays by `orchestrator_elsewhere` alone (a `started_by_me`
  watch, no named follow) records no activity events: the on-demand check sees no local watch and no
  follow interest on the session's host. The changeset's Wanted says "some watch (local, or a remote
  follow interest)" — this is that scope, held to. A follow carrying `wants_activity` covers the
  named-session case; if `started_by_me` activity following is wanted, the follow registration needs
  the ask carried per-child, which is a change of its own.

## Open questions

All three were put to the operator and answered on 2026-12-01 — see **Operator decisions** above:
the `regex` crate is approved, records are written on demand, and one event per call at its end.
