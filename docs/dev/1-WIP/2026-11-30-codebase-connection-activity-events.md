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

## Summary

A split-repo session runs its agent on one daemon and its codebase on another (the *codebase host*,
`codebase_daemon_instance_id`). When that host leaves the common room (laptop sleeps, network drops)
the agent's file/git/LSP calls fail with no explanation, and an orchestrator watching the session
sees nothing until the agent stalls. This change publishes two activities **on the split session
itself** — `codebase host <id> disconnected` and `codebase host <id> connected again after 2m 05s` —
of a new source `CodebaseConnection`, selectable by a new watch kind **`codebase_connection`**.

**No new polling.** `CodebaseConnectionWatcher` holds no loop, clock or LiveKit handle. Common-room
discovery already computes peer snapshots (`CommonRoomPeerRegistry::sync_from_room` →
`HostRegistry::record_snapshot(seen, departed, now)`); the wiring passes each snapshot's visible
instance ids to `on_peers`.

## Why stack on #1085

Both changes add a variant to `SessionNotificationSource` and `WatchKind` and the same exhaustive
arms (`SourceDto`, `streams.rs`, Telegram subscriber, `WatchKind::ALL`/`of`, the matcher's
own-activity block). Off master they conflict line-for-line in five files; on #1085 they don't.
n27 needs no n21 *behaviour*, only its arms — if n21 is dropped, rebase onto master and resolve the
five arms.

## Design

- **Subscription** `CodebaseHostSubscription { session_id, os_user, project_id, label, codebase_host }`.
  The daemon subscribes a split session when it starts or resumes with a codebase host ≠ its own
  instance id, re-subscribes on resume onto another host (replaces), unsubscribes on stop/end/delete;
  the liveness port (`SubscriberLiveness`, shared with trunk/PR watch) drops stale ones at the next snapshot.
- **Presence** per host: `Connected` / `Disconnected` with the time it went away. The first snapshot
  after a host is first watched is the **baseline** — silent if present; if absent it is recorded as
  away from that moment and its first sight is announced as `connected again`.
- **Transition** `CodebaseHostTransition { codebase_host, to, away_ms }` — one per host per snapshot,
  published once per live session on that host.
- **Notification**: `session_id` = the split session, `label` = its repo label, `kind: Activity`,
  `source: CodebaseConnection`. **Not** `is_a_sessions_own` — its subject is the session, so any watch
  on that session (orchestrator, `started_by_me`) matches it like any other kind.
- **Text**: `codebase host <id> disconnected`; `codebase host <id> connected again after <M>m <SS>s`.
- **Wiring (green)**: hold one `CodebaseConnectionWatcher` in the daemon; call `on_peers` from the
  discovery loop right after `sync_from_room` (participant connect/disconnect events); subscribe from
  the split start/resume path (`tddy-session-split` `svc_resume_split_wiring` / `split_start`).

## Scope

- [x] Contract: `tddy_session_activity::codebase_connection` — `todo!` bodies
- [x] `SessionNotificationSource::CodebaseConnection`, `WatchKind::CodebaseConnection`
      (`codebase_connection`), DTO / proto (`Unspecified`) / Telegram arms
- [x] Failing tests
- [ ] Green: `codebase_connection_text`, `codebase_connection_activity`, `CodebaseConnectionWatcher`
- [ ] Green: `WatchKind::ALL`/`of`; log `wants`; decide operator surfaces (see Q2)
- [ ] Green: daemon wiring — discovery snapshot → `on_peers`; split start/resume/stop → subscribe/unsubscribe
- [ ] Green: watch-tool docs / orchestrator prompt name `codebase_connection`

## Acceptance Tests

`packages/tddy-session-activity/tests/codebase_connection_acceptance.rs` (15, red): text for
disconnect / reconnect-with-duration; activity shape on the split session; not session-own;
baseline silent; leave announced; rejoin with away time; steady state silent; absent-at-baseline
then appears; one transition fans out to every session on the host; another host's departure
ignored; stopped session dropped; unsubscribe; re-subscribe onto another host; watched hosts.

`src/session_watches/matcher.rs` `codebase_connection_tests` (4: 3 red + 1 guard): kind parses;
record maps to kind; a watch on the split session matches; a watch on another session does not.

## Open questions

1. **Flap debounce**: LiveKit can drop and rejoin a participant within seconds. Announce every
   transition (planned), or require N s of absence before `disconnected`? A debounce needs a clock
   in `on_peers` (it has `now`) and a pending state.
2. **Operator surfaces**: should `disconnected` reach the drawer / Telegram / desktop (operator cares
   their laptop's sessions are stranded), or watchers only? Planned: watchers + project log; drawer
   arm decided in green (proto value needed then).
3. **Kind**: `Activity` for both (planned), or `AttentionRequired` for `disconnected` so it wakes an
   idle orchestrator via `watch_wake`?
4. Same-host split (codebase host == agent host) is never subscribed — confirm.
