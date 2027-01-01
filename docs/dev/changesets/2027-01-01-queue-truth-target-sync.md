# 2027-01-01 — A Coder target's item state reaches its queue, and a stalled event feed shows on the item

**Type:** Feature

`#queue-truth` 5/12. `tddy-changeset-format`'s `target_item_state` (the `.tddy/item-state.json` format and
its versioned parser); `tddy-work-queue-rules::target_staleness` (`FeedWatch`: follower more than 60 s
behind the log, or reads failing for more than 2 minutes); `tddy-work-queue`'s `TargetStateReconciler` and
`RoutedItemDoor` over the `TargetFiles`, `FollowerProgress`, `FeedAnnouncer` and `TargetReconcile` ports of
`api/state_sync.rs`; `tddy-session-lifecycle`'s `queue_state_sync` adapters (`RemoteShellTargetFiles`,
`HookFeedProgress`, `TargetMonitors`, `LoggedFeedAnnouncer`); `tddy-agent-launch`'s `HookFeed` and
`RemoteHookFollowers::hook_feed_of`; composed in `tddy-daemon`'s `queue_sync/target_state.rs`. Documented
in [pr-stacking.md](../../ft/coder/pr-stacking.md#item-state-from-a-coder-target-added-2027-01-01-queue-truth-512)
and [architecture.md](../../../packages/tddy-work-queue/docs/architecture.md).

Decisions kept: a state file read by short, independent reads, not an append log or a push from the target,
which would need network reach and credentials there; the daemon-side monitors are a bus subscriber so a
session is read on each of its notifications as well as every 15 s; the reconciler writes through the
routing door and only on a change; the stall's signal goes in its own batch; `session.` keys in a state
file are refused. Split with `fix/remote-session-events-relay`: that PR owns the follower's own states and
the operator notification (`hook_relay`); this adds the item's `session.events` signal and a lag measure
that needs no stream to end, and adds no notification source. Deferred:
[the lag the follower cannot see is not yet published as `hook_relay`](../todo/2027-01-02-target-feed-lag-not-yet-a-hook-relay-notification.md).
