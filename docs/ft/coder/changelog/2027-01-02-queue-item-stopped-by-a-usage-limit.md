# 2027-01-02 — A work item shows that its session is stopped by a usage limit

A Claude Code session whose account hits its usage limit now says so on its work item: *stopped by a usage limit —
resets 15:00* in danger, which wakes the queue's owner, and the reset as a machine-readable instant
(`usage_limit.resets_at`) for the queue view and readiness. The stop is seen through Claude Code's `StopFailure`
hook, installed with the other hooks; it is not shown as an idle turn, and the next turn clears it. See
[pr-stacking.md § A session stopped by a usage limit](../pr-stacking.md#a-session-stopped-by-a-usage-limit-added-2027-01-02-queue-truth-812).
