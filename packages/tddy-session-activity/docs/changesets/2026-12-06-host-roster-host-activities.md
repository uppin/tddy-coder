# 2026-12-06 — A session's hosts roster emits watchable `host` activities

**Type:** Feature

The eighth node of the `#host-roster` streak ([#1127](https://github.com/uppin/tddy-coder/pull/1127)):
the `host` watch kind, beside `codebase_connection` (#1089's pattern).

- **`session_notification.rs`** (tddy-daemon-kernel) — `SessionNotificationSource::Host`, in
  `is_a_sessions_own`: a host change is the roster owner's own activity, so the owner's self-watch
  hears it and its agent is told like its other own-activity records.
- **`session_watches/matcher.rs`** — `WatchKind::Host` (`"host"`) in `ALL` (15), `as_str`, `parse`,
  `of`, and the matching arm: a `Host`-source record is the owner's own activity, matched like its
  own trunk and message records. Two kind-tie tests (`host_is_a_kind_the_tools_take…`,
  `the_roster_owners_self_watch_on_host_hears_its_hosts…`).
- **`project_notification_log/storage/dto.rs`** — the `SourceDto::Host` variant with both `From`
  impls, persisted in the log like every source.
- **`streams.rs`** — `ProtoSessionNotificationSource::Unspecified`; activity kinds stay Rust-only
  on the wire, as #1089.
- **`telegram_session_subscriber.rs`** — the skip arm: a host change never pages the operator.

The producer lives in `tddy-host-roster` (its diff needs the roster views, so the dependency runs
roster → session-activity, never the reverse) and is wired by `tddy-daemon`; see
`packages/tddy-session-activity/docs/session-notifications.md` § Session watches for the kind and
`packages/tddy-host-roster/docs/activity.md` for the event shapes.
