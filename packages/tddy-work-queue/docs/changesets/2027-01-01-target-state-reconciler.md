# 2027-01-01 — The target state reconciler, the feed stall rule and the routed item door

**Type:** Feature

`#queue-truth` 5/12. `state_sync::TargetStateReconciler` (state file → signals, feed → `session.events`,
write only a change), `RoutedItemDoor`, `rules::target_staleness` and the `TargetFiles`,
`FollowerProgress`, `FeedAnnouncer` and `TargetReconcile` ports. See
[architecture.md](../architecture.md). The target-side format is `tddy-changeset-format`'s
`target_item_state`.
