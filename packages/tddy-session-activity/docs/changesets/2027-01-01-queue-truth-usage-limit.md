# 2027-01-01 — A session stopped by a usage limit is marked on its item

**Type:** Feature

`#queue-truth` 8/12. The rules crate's `usage_limit` reads a `StopFailure` (usage limit or not, its reset time and instant); `hook_status` gains `UsageLimited`; `hook_request` reports a usage-limited `StopFailure` as that status and carries the reset time into the notification text. See [session-notifications.md](../session-notifications.md) § Work-queue changes.
