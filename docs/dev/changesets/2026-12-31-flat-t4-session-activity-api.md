# 2026-12-31 — Agent launch and split sessions reach session activity through its api

**Type:** Refactor (#1641, `#flat-t4` n70)

- `tddy-session-activity/api` holds the session records ports (`SessionCatalog`, `SessionDeletion`,
  `AnswerWaitRecord`, `SessionRecords`) and values (`SessionEntry`, `SessionLiveness`, `TranscriptLine`), and
  the notification subscriber, own-session SSH keys, presenter observers and codebase-host watch.
  `CodebaseHostSubscription` and `is_daemon_managed_worktree` are rules. Nothing is re-exported at an old path.
- `HostSessionRecords` implements the records ports, each method one call of the function behind it; the
  session host injects it into the launch and split topics.
- `tddy-agent-launch` and `tddy-session-split` no longer depend on the implementation. Allowlist rows P26 and
  P331 are cut.
- A split session on a host with no codebase watcher logs a warning naming the session and codebase host.
- `LaunchSessions.session_watches`, written and never read, is gone.
- `host_launch_delivery_acceptance` runs in `tddy-session-lifecycle/whole/wiring-tests`.
