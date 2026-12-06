# 2026-12-06 — A session's hosts roster emits watchable `host` activities

**Type:** Feature

The eighth node of the `#host-roster` streak ([#1127](https://github.com/uppin/tddy-coder/pull/1127)),
based on `feature/host-roster/coder-schedule`. The `host` watch kind end to end: the kind in every
place #1089's `codebase_connection` lists one, the diff of the roster's successive views with an
unreachable debounce, the publisher wired into the daemon beside the poller, and the owner
resolution that addresses every event.

- **tddy-daemon-kernel** — `SessionNotificationSource::Host`, in `is_a_sessions_own` (a host
  change is the roster owner's own activity, so the owner's self-watch hears it).
- **tddy-session-activity** — `WatchKind::Host` (`"host"`) in `ALL` (15), `as_str`, `parse`, `of`;
  the notification-log DTO variant with both `From` impls; `streams.rs` → `Unspecified` (the wire
  stays Rust-only, as #1089); the matcher's own-activity arm; the telegram skip arm. Two kind-tie
  tests in `session_watches/matcher.rs`.
- **tddy-host-roster** — the whole implementation, in `src/activity.rs` and
  `src/session_owners.rs` (details in
  `packages/tddy-host-roster/docs/changesets/2026-12-06-host-roster-host-activities.md` and the
  wrapped `docs/activity.md`): `HostEvent` (ten sub-types), `host_event_text`, `host_activity`,
  `diff_roster_views` with `UnreachableDebounce` (15 s, one event per transition, outages told
  once), `HostActivityPublisher`, `ConfiguredSessionOwners`, and one `pub(crate)` `last_view_of`
  on the roster.
- **tddy-daemon** — wiring only: `wire_host_roster` takes the session-notification bus and spawns
  the publisher beside the poller; `ConfiguredSessionOwners` is built from `DaemonConfig`'s live
  users map and the sessions-base resolver.
- **tddy-tool-engine** (`WATCH_KINDS`, 15), **tddy-tools** (monitor `--kinds` help),
  **tddy-automations** (`EVENT_KINDS`, 11), **tddy-daemon-rpc** (`watch_wake`: an idle orchestrator
  watching `host` is woken) — the kind lists and the wake rule.

Decisions worth finding later: one kind with sub-types (the ten events share a subject, operator
decision at planning); `reachable` pairs `unreachable` so a watcher can tell a recovery from
silence; a deadline that moved earlier is told as scheduled again, with the old time; a cancelled
lifecycle task announces nothing (whoever cancelled acted deliberately); subscriptions are taken
synchronously in `spawn` so no roster update is lost before the spawned body first polls; the owner
is resolved live from the configured OS users' sessions dirs — first user whose sessions dir holds
the session wins — so a task ending after a restart still reaches its owner.

Validation closed the one gap it found (the daemon wiring was missing from the first green pass and
was landed as its own milestone). Three files carry `oversized-file` records with proposed splits
(`packages/tddy-host-roster/docs/code-issues/oversized-file-activity.md`,
`packages/tddy-daemon/docs/code-issues/oversized-file-host-roster-wiring.md`,
`packages/tddy-daemon/docs/code-issues/oversized-file-mount-host.md`) — deferred by operator
instruction in this PR's wrap, not split. The streak's successors consume the kind: n9 (tools), n10
(UI).
