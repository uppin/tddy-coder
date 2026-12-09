# 2026-12-08 — A session whose target cannot be asked lists as unreachable, never live

**Type:** Bug Fix · `#live-truth` 3/5, PR [#1182](https://github.com/uppin/tddy-coder/pull/1182)

A detach watcher whose last probe could not be asked holds its session **unreachable**, not live. The
shipped 15-minute hold (`#target-reconnect`) — hold a session live through unreachability, release
past the grace — is superseded: "cannot be asked" is never live, and there is no release. A watcher
starts unable to say whether its agent lives, so a client that drops onto an unanswerable target
leaves its session unreachable, not live; a target that answers alive moves the session to live
within one probe, and the watcher keeps probing at its backoff cap for as long as the unreachability
lasts.

A listing now says **how** live a session is in `SessionEntry.liveness`: `LIVE` (held — the only
state `is_active` is true for), `UNREACHABLE`, `WAS_LIVE` (nothing holds it, but the
[agent-run record](../../daemon/session-liveness.md#the-agent-run-record) says running) and `STOPPED`.
Branch ownership claims an unreachable holder's branch, and a project's running-session delete
refusal blocks on an unreachable session, as on a running one.

- `tddy-cli-sessions`: `DetachWatchers` keeps held-alive and unreachable sets; `unreachable_agent_sessions()`.
- `tddy-daemon-kernel`: `LiveSessions::{with_unreachable, is_unreachable, may_be_running}`.
- `tddy-agent-launch`: the live-set assemblies carry the unreachable set beside the live one.
- `tddy-session-activity`: `SessionLiveness`, derived by `session_reader` from what the daemon holds
  and what the session's directory records.
- `tddy-service`: the `SessionLiveness` enum and `SessionEntry.liveness = 46`.

`2026-12-07-unreachable-coder-sessions-listed-active-after-restart` is resolved here and deleted from
the backlog: its fixes 1, 2 and 4 landed in `#live-truth` 1/5 (#1180), and fix 3 — unreachable is not
live — is this change.

Per-package records: [tddy-cli-sessions](../../../packages/tddy-cli-sessions/docs/changesets/2026-12-08-liveness-states.md) ·
[tddy-daemon-kernel](../../../packages/tddy-daemon-kernel/docs/changesets/2026-12-08-liveness-states.md) ·
[tddy-agent-launch](../../../packages/tddy-agent-launch/docs/changesets/2026-12-08-liveness-states.md) ·
[tddy-session-activity](../../../packages/tddy-session-activity/docs/changesets/2026-12-08-liveness-states.md) ·
[tddy-service](../../../packages/tddy-service/docs/changesets/2026-12-08-liveness-states.md) ·
[tddy-client-web](../../../packages/tddy-client-web/docs/changesets/2026-12-08-liveness-states.md).
