# 2026-12-08 — A session whose target cannot be asked lists as unreachable, never live

**Type:** Bug Fix · `#live-truth` 3/5, PR [#1182](https://github.com/uppin/tddy-coder/pull/1182)

A detach watcher that cannot ask its session's location holds it **unreachable** — its agent may run,
nobody can tell — never live, with no grace-release. A listing says how live a session is
(`SessionEntry.liveness`: `LIVE`, `UNREACHABLE`, `WAS_LIVE`, `STOPPED`), with `is_active` true for
`LIVE` only, and branch ownership and the project soft-delete refusal treat an unreachable holder as
possibly running.

- [Session liveness](../session-liveness.md) — [the rule](../session-liveness.md#the-rule), [the liveness states](../session-liveness.md#summary), [who reads it](../session-liveness.md#who-reads-it).

A session whose run is recorded running and that nothing holds lists **was-live**: it was running
when the daemon stopped, and is reactivated on demand.
