# 2026-11-29 — Cross-host watch follows name the watcher's per-run routing id

**Category:** Known gap
**Source:** n16 (cross-host watch + back channel fail after daemon restart, session 01a20f10),
found during the cross-host token investigation (PR: the durable-orchestrator-host fix)

A cross-host watch (`CreateSessionWatch` naming a session on another host) registers a follow on
that host: `FollowRequest.follower_daemon_instance_id` is stamped with the watcher daemon's
**routing** id (`packages/tddy-daemon-rpc/src/exec_tool/project_home_watches.rs:151`, from
`local_instance_id_for_config`). On a daemon that mints its routing id per run
(`daemon_instance_id_append_startup_timestamp`, the shipped desktop template) that id dies with the
process, and the watch itself survives the restart (it is persisted in `session-watches.json`).

After such a restart the follow on the watched host names an id the roster no longer lists — and no
row can recover it, because a dead routing id matches no peer's durable `host_id` either. The
watched host's relay keeps the records it owes but cannot deliver them until the watch's next
**renewal** re-registers the follow under the fresh routing id (`project_home_watches.rs` "a
renewal asks again"); events produced between the restart and that renewal are counted as lost.

The orchestrator-link half of the same shape is closed (a spawn records the durable
`orchestrator_daemon_instance_id`, and `PeerRouting::classify_*` resolves a recorded durable id
through `EligibleDaemonSource::routing_instance_id_of`); the follow registration is not.

## Found while touching this code

The `activity` watch kind (2026-11-30, `docs/dev/changesets/2026-11-30-watch-any-activity.md`)
inherits this gap for its own follows — and makes the loss visible where it was silent: a
destination that goes unreachable is now reported to the watches that follow its sessions as a
`host_unreachable` record, counted in their `lost`, so an un-renewed follow's loss is seen instead
of merely suspected. The gap itself is unchanged.

## What would close it

Stamp `FollowRequest.follower_daemon_instance_id` with the watcher daemon's **durable** id
(`local_base_instance_id_for_config`) — the follow is a record that outlives the process, exactly
like a changeset's orchestrator host — and let the relay's `RelayPorts` resolution accept both
spellings the way `PeerRouting` now does. Test in the same in-memory two-daemon world
(`cross_host_back_channel_after_restart`): a watch created before the restart keeps delivering
after it, with no renewal needed.

## Recommendation

Small, same shape as the orchestrator-link fix; do it when cross-host watches are next touched —
it is not worth a stack of its own.
