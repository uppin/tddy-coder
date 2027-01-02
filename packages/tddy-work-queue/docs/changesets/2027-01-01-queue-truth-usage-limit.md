# 2027-01-01 — A session stopped by a usage limit is marked on its item

**Type:** Feature

`#queue-truth` 8/12. `item_signals::lifecycle_signals` writes `session.lifecycle` and the structured `usage_limit.resets_at` (set for a usage limit that named its reset, cleared by every other lifecycle); `QueueLifecycleSync` and `RoutedLifecycleSync` write it. See [architecture.md](../architecture.md).
