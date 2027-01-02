# 2027-01-01 — The work queue's existing activities are published beside the state door, not through it

**Category:** Deferred from `#queue-truth` 1/12
**Source:** `state-sync` changeset (PR #1696)

`tddy-daemon-rpc`'s `work_queue::activity` (`WorkQueueActivities`, reorder, parents, land, propagate,
refusal, schedule firing, group-stack changes) publishes its `work_queue` records on its own path, while
every change to an item's signals is announced by the queue's state door (`tddy-work-queue`'s
`StoreStateSync` through `tddy-session-lifecycle`'s `QueueActivityPublisher`). The two build the same
notification twice.

**Why deferred:** the publish sites in `tddy-daemon-rpc` are files the open flat-dependencies rows P126,
P128, P151 and P146 are still cutting; editing them here would make those rows' PRs conflict. The door
announces only what it writes, so leaving the old sites alone is safe.

**Narrowed by `pr-state` #1703 (`#queue-truth` 7, in gh stack #1712):** pull-request changes are now
announced through the door — the queue's PR sync writes `pr.*` signals through it, and the owner's
`PrWatcher` no longer reports a queue item's PR. What is left is for the stack's sweep node: reorder,
parents, land, propagate, refusal, schedule firing and group-stack changes.

**What would close it:** once those rows have landed, route the existing publish sites through one
activity builder shared with the door (the notification's fields and the wake rule), and delete the
duplicate.
