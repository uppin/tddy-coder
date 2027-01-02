# 2027-01-01 — A session stopped by a usage limit is marked on its item

**Type:** Feature

`#queue-truth` 8/12. `queue_state_sync::lifecycle_of` reads the `UsageLimited` status notification as `SessionLifecycle::UsageLimited` (reset time from its text, instant on the host's clock) and ignores the idle crossing the same status makes. See [session-notifications.md](../../../tddy-session-activity/docs/session-notifications.md) § Work-queue changes.
