# 2027-01-02 — Count CI slots from the inbox's running checks

**Category:** Deferred from `#queue-truth` 6/12
**Source:** `readiness-limits` changeset (PR #1702)

The CI-slot hold compares the number of items with running checks with the queue's `ci_slots`. The evaluator
takes that set as `HoldFacts.items_with_running_checks` and is tested with it, but the daemon's
`HoldFactsSource` (`tddy-daemon`'s `runtime/queue_sync/holds.rs`, a `TODO(readiness-limits)`) fills it empty:
the running-check state of a PR is read from the GitHub inbox, whose per-queue subscription
(`#queue-truth` 7/12, `pr-state`) is the node that builds it.

**Why deferred:** it needs the inbox subscription and the `pr.*` signals of the next node; reading the
inbox here would build a second subscription for the same queue.

**What would close it:** once `pr-state` lands, fill `items_with_running_checks` from the items whose
`pr.checks` signal reads running, refresh the holds on each `pr.*` change (an event, not a timer), and
delete the `TODO(readiness-limits)`.
