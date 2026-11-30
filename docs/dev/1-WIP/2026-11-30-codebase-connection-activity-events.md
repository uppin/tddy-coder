# Changeset: a split-repo session's codebase host connection emits `disconnected` / `connected` activity

**Date**: 2026-11-30
**Status**: 🔴 Red (contract + failing tests)
**Type**: Feature
**Work item**: n27 (queue `01a20f10-4a30-7df1-8c63-d12aec760d68`)
**Base**: stacked on #1085 (n21, `feat/github-pr-activity-events`)

## Affected Packages

`tddy-daemon-kernel`, `tddy-session-activity`, `tddy-telegram-control` (skip arm),
`tddy-session-lifecycle` / `tddy-daemon-livekit` (wiring, green), `tddy-daemon-rpc` (wake, green)

## Related Feature Documentation

- [docs/ft/daemon/remote-codebase-mode.md](../../ft/daemon/remote-codebase-mode.md) — split sessions
- [docs/ft/daemon/project-concept.md](../../ft/daemon/project-concept.md) — § Watching sessions
- #1085 changeset `2026-11-30-github-pr-activity-events.md` — the pattern reused

## Requirements (from work item n27)

1. `disconnected` when the repo/worktree host stops answering — **with the host and the reason**;
   `connected` when it answers again **and on first establishment**. One event per transition, **no flapping spam**.
2. A new `WatchKind` so watches match them — an orchestrator chain-watching sees them and
   `WaitSessionWatchEvents` surfaces them.
3. **The session's own agent is told** (back channel / activity), so it can stop touching the repo
   while disconnected, keep using the tools that still work, and resume on `connected`.
4. **Launch guidance** names the events and what to do on each.
5. **A cross-host watch/wait keeps working when one host is unreachable**, reporting that host as
   disconnected instead of failing the whole call. Observed: `WaitSessionWatchEvents` failed with
   "stream … holds none of these watches" while udoo answered `ReadSessionTerminal` with
   `DEADLINE_EXCEEDED` "peer in common room but RPC participant did not answer".

## Summary

A split-repo session runs its agent on one daemon and its codebase on another (the *codebase host*,
`codebase_daemon_instance_id`). When that host stops answering, the agent's file/git/LSP calls fail
with no explanation and an orchestrator watching the session sees nothing until the agent stalls.
This change publishes, **on the split session itself**, a new source `CodebaseConnection`
(watch kind **`codebase_connection`**):

- `codebase host <id> connected` — first establishment
- `codebase host <id> connected again after 2m 05s`
- `codebase host <id> disconnected: left the common room`
- `codebase host <id> disconnected: did not answer: <failure>`

**No new polling.** The watcher has no loop, clock or LiveKit handle. It takes three inputs the
daemon already has — discovery snapshots (`on_peers`, after `CommonRoomPeerRegistry::sync_from_room`),
failed calls to the host (`on_unanswered`, e.g. a `DEADLINE_EXCEEDED` from the peer RPC
participant), and successful ones (`on_answered`) — plus a `settle(now)` tick that announces a
host that has been away for the whole debounce.

## Why stack on #1085

Both changes add a variant to `SessionNotificationSource` and `WatchKind` and the same exhaustive
arms (`SourceDto`, `streams.rs`, Telegram subscriber, `WatchKind::ALL`/`of`, the matcher's
own-activity block). Off master they conflict line for line in five files; on #1085 they don't.
n27 needs no n21 *behaviour*, only its arms: if n21 is dropped, rebase onto master and resolve the
five arms.

## Design

- **Subscription** `CodebaseHostSubscription { session_id, os_user, project_id, label, codebase_host }`.
  Subscribed when a split session starts/resumes with a codebase host ≠ its own instance id; a
  resume onto another host replaces it; unsubscribed on stop/end/delete; the shared
  `SubscriberLiveness` port drops stale ones.
- **Presence** per host: unknown → `Connected` on the first sight or answer (**announced**:
  first establishment) → *away since t* (reason `LeftTheRoom` or `DidNotAnswer(failure)`) →
  `Disconnected` once away ≥ `debounce_ms` (**announced once**, with the reason) → `Connected`
  on return (**announced** with `away_ms`). A return inside the debounce announces **nothing**.
  An `on_unanswered` host stays away even while it still shows in the room, until `on_answered`.
- **Transition** `CodebaseHostTransition::{Connected{host, away_ms}, Disconnected{host, reason}}` — one
  per host, published once per live session on it.
- **Notification**: `session_id` = the split session, `label` = its repo label,
  `kind: AttentionRequired` (its own agent must act on both), `source: CodebaseConnection`.
  Not `is_a_sessions_own`: watchers of the session (orchestrator, `started_by_me`) match it.
- **Own agent** (req. 3): the matcher's own-activity exception admits `CodebaseConnection` on the
  owner's own session, so the split session's inbox self-watch delivers it to its agent and
  `watch_wake` wakes an idle one.
- **Guidance** (req. 4): `agent_notify_guidance.md` gains `## Your codebase connection`: on
  `disconnected` stop touching the repository (no file, git, build or LSP calls), report with
  `tddy-tools notify` / send, wait for `connected`; on `connected` resume.
- **Cross-host watches** (req. 5): `DaemonProjectHome::follow_elsewhere`
  (`tddy-daemon-rpc/src/exec_tool/project_home_watches.rs`) today returns the first host's refusal
  and fails the whole create/renew. Green: a refusal or timeout for one host records
  `unreachable_host_activity(session, …, host, failure)` in the watch owner's log for that session
  (matching the watch as `codebase_connection`) and the call succeeds for the rest; the follow is
  retried on the next renew, and a successful follow records `connected again`. The
  `UnknownStream` refusal observed alongside must be reproduced in green — whether a host timeout
  dropped the stream's lease — and fixed in the same place.
- **Wiring (green)**: one watcher in the daemon; `on_peers` from the discovery loop; `on_unanswered`
  / `on_answered` from the peer-RPC client's outcome for calls addressed to a watched host;
  `settle` on a ~1 s tick; subscribe from `tddy-session-split` start/resume (`split_start`,
  `svc_resume_split_wiring`).

## Scope

- [x] Contract: `tddy_session_activity::codebase_connection` (`todo!` bodies) incl. `DisconnectReason`,
      debounce, `on_unanswered`/`on_answered`/`settle`, `unreachable_host_activity`
- [x] `SessionNotificationSource::CodebaseConnection`, `WatchKind::CodebaseConnection`
      (`codebase_connection`), DTO / proto (`Unspecified`) / Telegram arms
- [x] Failing tests (below)
- [ ] Green: watcher + text + activity
- [ ] Green: `WatchKind::ALL`/`of`; own-activity exception; `watch_wake` on `CodebaseConnection`
- [ ] Green: guidance section in `agent_notify_guidance.md`
- [ ] Green: `follow_elsewhere` partial success + unreachable record; reproduce/fix the `UnknownStream` refusal
- [ ] Green: daemon wiring (discovery, peer-RPC outcomes, settle tick, split start/resume/stop)
- [ ] Green: watch-tool docs / orchestrator prompt name `codebase_connection`

## Acceptance Tests

`packages/tddy-session-activity/tests/codebase_connection_acceptance.rs` (20, red bar one guard):
text for first connect, reconnect with duration, disconnect with each reason; activity shape
(`AttentionRequired`, on the split session); not session-own (guard); subscribing silent; first
sight → `connected`; away past debounce → one `disconnected`; flap inside debounce → nothing;
return → `connected again after`; in-room-but-silent host → `disconnected: did not answer`;
answer after silence → `connected again`; steady state silent; fan-out one transition to every
session on a host; other host ignored; stopped session dropped; unsubscribe; re-subscribe onto
another host; watched hosts; unreachable followed host → disconnect record of the watched session.

`packages/tddy-session-activity/src/session_watches/matcher.rs` `codebase_connection_tests` (5):
kind parses; record maps to kind; a watch on the split session matches; **the split session's own
self-watch matches** (own agent told); a watch on another session does not (guard).

`packages/tddy-agent-launch/src/codebase_connection_guidance_tests.rs` (2): the guidance names both
events and the watch kind; it says to stop repo work, report, wait for `connected`, resume.

Not red-tested here (green, in `tddy-daemon-rpc`): `follow_elsewhere` partial success — its port
fakes live in that crate's test util; the green adds an acceptance test there.

## Open questions

1. **Detection source**: discovery presence alone, plus failed/successful peer-RPC calls
   (planned — covers "in the room but not answering"), or also a heartbeat RPC to each watched host?
   Failed exec calls only report while the agent is calling; a heartbeat would catch an idle loss.
2. **Which session kinds first**: managed codebase across daemons (planned, this PR), then SSH
   target and Coder target (their "host" is not a daemon peer — a different detector feeding the
   same `on_unanswered`/`on_answered`).
3. **Debounce threshold**: `DEFAULT_DISCONNECT_DEBOUNCE_MS = 15 s` planned; tests use 10 s.
4. **Operator surfaces**: does `disconnected` also reach the drawer / Telegram / desktop?
   Planned: watchers + project log + the session's own agent only.
5. Same-host split (codebase host == agent host) is never subscribed — confirm.
