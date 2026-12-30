# 2026-12-30 — Kernel notices, the operator channel and the activity feeds in the kernel's api

**Type:** Refactor

PR #1593 (`#flat-t4` 28) cuts the allowlist rows `P156` (`tddy-daemon-sandbox`), `P182`
(`tddy-host-roster`), `P248` (`tddy-session-activity`) and `P354` (`tddy-telegram-control`), each
`-> tddy-daemon-kernel`.

- `tddy-daemon-kernel/api` holds the session-notification values, the `OperatorChannel` port with its
  `awaits_operator` rule, and the feed ports `AgentActivitySink`, `AgentActivity`, `ToolTurnPairs`
  and `ConversationFrameFeed`. The hub and the frames, with their state, stay in the kernel.
- The four crates name the api and the kernel config library only. Their hosts inject the feeds and
  `UserDirs`; each is a required field or argument.
- `tddy-session-activity` no longer re-exports the notification types or the kernel's user-path
  resolvers.
- 13 `tddy-session-activity` suites that run over the real hub are in
  `tddy-session-activity/whole/wiring-tests`.

## Decisions

- The feeds became ports because an api keeps no state. The jail bridge gets the one-method
  `AgentActivitySink`, since it only publishes.
- The hub and the frames keep their inherent methods and the trait impls delegate, so callers of the
  concrete types need no edit.
- Callers outside the four crates name the types through `tddy_daemon_kernel::session_notification`;
  `KeyOperation` is named from `tddy-ssh-key/api`.
- The suites moved rather than take a fake: they assert pairing and de-duplication the hub does, and a
  library for tests may not depend on the interface that owns the record type.
- `UserDirs` is injected although every call passes a data directory, so that the path rule is not
  copied into two crates.
- `awaits_operator` (a pure rule over a message) and `NoOperatorChannel` (holds nothing) are in the
  api.
- `svc_activity_ports.rs` grew by one line (512 to 513, already over the 500-line budget). Its split
  is left to [the backlog entry](../todo/2026-12-10-svc-activity-ports-oversized.md).
- Full-repo compile and tests are left to CI. The test runs of the daemon-side packages
  (`tddy-agent-launch`, `tddy-session-lifecycle`, `tddy-daemon-rpc`, `tddy-desktop`, `tddy-daemon`)
  predate the last rebase, onto `ea71372ed`.

Durable reference: [`daemon-kernel.md`](../../../packages/tddy-daemon-kernel/docs/daemon-kernel.md),
[`activity-service.md`](../../../packages/tddy-session-activity/docs/activity-service.md),
[`flat-dependencies.md`](../guides/flat-dependencies.md).
