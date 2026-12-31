# tddy-session-activity

What an agent is doing, what a session's status is, and the transcript of both:
`activity.ActivityService`, eight RPCs. Agent activity records and session-status hooks come in;
live activity streams, session notifications, worktree deltas and ACP transcript replay go out. It
also holds the session catalog's daemon side: reading, enriching and deleting the sessions under an
OS user's sessions tree.

Extracted from `tddy-daemon` by `#unbundle` node 7; the catalog modules came from
`tddy-session-lifecycle` in `#carve` 15 ([#526](https://github.com/uppin/tddy-coder/pull/526)).

## Quick Start

### Testing
```bash
./test -p tddy-session-activity
```

That runs 64 tests: the session catalog's (unit tests in its modules, and
`whole/wiring-tests/tests/worktree_removal_eligibility.rs`), the presenter observer's run condition and per-event
delivery (`presenter_observer_task.rs`), and the operator-channel bus adapter
(`tests/operator_channel_subscriber_acceptance.rs`). ⚠ **The activity service itself has no test of
its own.** Every assertion about it is made from `packages/tddy-daemon/tests/` — the
notification, activity-delta and ACP-replay suites stayed there because each is pinned by
`ConnectionServiceImpl` or `test_util::{test_service, TEST_TOKEN}`. That is a recorded gap, not a
design:
[`docs/dev/todo/2026-09-12-tddy-session-activity-has-no-tests-of-its-own.md`](../../docs/dev/todo/2026-09-12-tddy-session-activity-has-no-tests-of-its-own.md).

## Architecture

Six of the eight methods resolve a session directory the **serving** host derives from the caller's
own token; the two hook reports resolve theirs from the OS user whose per-session `hook_token` they
present. None of them trusts a path or an OS user the request supplied, which is why `ActivityPorts`
carries resolvers rather than values.

Peer routing on `daemon_instance_id` is the daemon's (`PeerRoutedActivity`), as is a session's
display label, which is read from the enrichment that serves `ListSessions` — family C, which stays
in the daemon.

An operator's chat is reached only through the kernel's `OperatorChannel` port: the presenter observer
hands it a workflow session's presenter events, and `OperatorChannelSubscriber` registers it on the
notification bus. The crate names no Telegram crate.

A session's first activity delta is tick **1**, not 0, so it is distinguishable from the wire's
`NO_TICK`. The rule and its compile-time invariant live in `tddy_service::session_activity`, beside
the proto, because the consumer is `tddy-session-sync` — a standalone binary that must not acquire
this crate's dependency tree for three symbols.

The crate's reusable surface is split into two parts beside the implementation, both re-exported so
every old path keeps resolving: `api/` (`tddy_session_activity_api`) — the hook request / decision
codecs, the host's process-table probes and the `NotificationPublisher` / `SessionLabels` ports a
leaf crate consumes — and `rules/` (`tddy_session_activity_rules`) — the pure hook-status
vocabulary, the active/idle transitions and the Antigravity guard.

`tddy-coder`'s session participant is the **second server** of four of these methods, for
LiveKit-routed sessions, at the same coordinate.

The trunk watch's polling rule — `TrunkPoller`, one poll of a project's trunk branch folded into
`TrunkChange::Landed` / `TrunkChange::Rewritten` — lives here too (`src/trunk_watch.rs`, with
`tests/trunk_feed.rs`), moved from `tddy-github`, whose interface carries the `TrunkFeed` trait and
values it reads through.

## Documentation

### Product Requirements (What)
- [session-notifications.md](../../docs/ft/daemon/session-notifications.md) — the notification feature
- [agent-activity-pane.md](../../docs/ft/web/agent-activity-pane.md) — the browser's activity and replay panes
- [inactive-session-activities.md](../../docs/ft/web/inactive-session-activities.md) — replay for a session that is not running
- [acp-replay-lazy-tool-bodies.md](../../docs/ft/coder/acp-replay-lazy-tool-bodies.md) — why replay frames omit tool bodies
- [session-worktree-sync.md](../../docs/ft/daemon/session-worktree-sync.md) — what the delta ticks feed
- [telegram-notifications.md](../../docs/ft/daemon/telegram-notifications.md) — the operator channel registered on the bus

### Technical Implementation (How)
- [activity-service.md](./docs/activity-service.md) — the eight methods, the ports, the tick rule and the routing split
- [agent-activity.md](./docs/agent-activity.md) — the log, the hub, the stream modes, the ACP transcript and the lazy tool bodies
- [session-notifications.md](./docs/session-notifications.md) — the bus, the classification table, the subscribers and their interest filters
- [session-catalog.md](./docs/session-catalog.md) — reading, enriching and deleting sessions: `session_reader`, `user_sessions_path`, `session_list_enrichment`, `session_deletion`

## Related Packages
- [tddy-service](../tddy-service/docs/) — owns `activity.proto`, `types.proto` and the tick constants
- [tddy-daemon](../tddy-daemon/docs/connection-service.md) — the host: its ports, its peer routing, its operator channel and the session label
- [tddy-daemon-livekit](../tddy-daemon-livekit/docs/session-room.md) — the session room whose poll loop fills the delta ring
- [tddy-session-sync](../tddy-session-sync/docs/) — the delta consumer, and the reason the tick rule lives in `tddy-service`
- [tddy-coder](../tddy-coder/docs/) — the second server of families M and N
- [tddy-daemon-kernel](../tddy-daemon-kernel/docs/daemon-kernel.md#ports) — publishes `AgentActivityHub`, `now_unix_ms`, the `OperatorChannel` port, the `awaits_operator` rule and the `SessionNotification` types
